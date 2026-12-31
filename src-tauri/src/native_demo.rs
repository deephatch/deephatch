//! Feature-gated, local synthetic demonstration of the native vault boundary.

use std::{
    collections::BTreeMap,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
};

use deephatch_core::{
    SessionPermit,
    clipboard_expiry::{ConditionalClear, ConditionalClearResult},
    vault_browse::{
        BrowseCollection, BrowseItem, BrowseSelection, BrowseSummary, MAX_TITLE_QUERY_BYTES,
        RecordKind,
    },
    vault_service::VaultService,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{
    Emitter, Manager, RunEvent, WebviewWindowBuilder, WindowEvent,
    ipc::{Invoke, InvokeBody},
    webview::{NewWindowResponse, PageLoadEvent},
};

#[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
use deephatch_core::vault_browse::BrowseDetail;

#[cfg(all(windows, feature = "win-observer-host"))]
mod windows;

mod reveal;
use reveal::kind_name;

use crate::{MAIN_WINDOW_LABEL, allows_shell_document, command_boundary::is_main_packaged_webview};

#[cfg(feature = "native-demo-smoke")]
mod smoke;

#[cfg(all(
    target_os = "macos",
    any(feature = "mac-quick-access", feature = "native-local-host")
))]
mod mac;

#[cfg(all(target_os = "linux", feature = "gnome-session"))]
mod gnome;

#[cfg(any(
    all(target_os = "linux", feature = "gnome-session"),
    all(test, feature = "native-local-host")
))]
mod gnome_gate;

#[cfg(feature = "native-local-host")]
mod local;
#[cfg(feature = "native-local-host")]
pub use local::run_local;

#[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
mod edits;
#[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
mod generator;
#[cfg(all(
    feature = "sample-import-host",
    not(any(feature = "native-local-host", feature = "native-search-smoke"))
))]
pub mod imports;
#[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
mod notes;
#[cfg(all(
    feature = "sample-otp-host",
    not(any(feature = "native-local-host", feature = "native-search-smoke"))
))]
pub mod otp;
#[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
mod records;

const DATASET: &str = include_str!("../../dev/vaultwarden/synthetic-dataset.json");
const DENIED: &str = "Native demo command denied";
const LOCK_EVENT: &str = "demo-locked";

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum FixtureItem {
    SecureNote {
        id: String,
        title: String,
        notes: String,
    },
    Card {
        id: String,
        title: String,
    },
    Identity {
        id: String,
        title: String,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DemoDetails {
    card: BTreeMap<String, String>,
    identity: BTreeMap<String, String>,
}

impl FixtureItem {
    fn into_browse(self, details: &mut DemoDetails) -> BrowseItem {
        match self {
            Self::SecureNote { id, title, notes } => BrowseItem::SecureNote { id, title, notes },
            Self::Card { id, title } => BrowseItem::Record {
                id,
                title,
                kind: RecordKind::Card,
                fields: std::mem::take(&mut details.card).into_iter().collect(),
            },
            Self::Identity { id, title } => BrowseItem::Record {
                id,
                title,
                kind: RecordKind::Identity,
                fields: std::mem::take(&mut details.identity).into_iter().collect(),
            },
        }
    }
}

#[derive(Serialize)]
struct Summary<'a> {
    id: &'a str,
    title: &'a str,
    kind: &'static str,
}

struct DemoSession {
    #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
    editable: std::collections::BTreeSet<String>,
    #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
    edit: Option<edits::Revision>,
    #[cfg(all(
        feature = "sample-import-host",
        not(any(feature = "native-local-host", feature = "native-search-smoke"))
    ))]
    imports: imports::SessionImports,
    #[cfg(feature = "native-local-host")]
    activity: std::time::Instant,
    token: String,
    permit: SessionPermit,
    visible: BTreeMap<String, BrowseSelection>,
    selected: Option<String>,
}

#[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
impl DemoSession {
    fn invalidate_after_change(&mut self) {
        self.edit = None;
        #[cfg(feature = "sample-import-host")]
        {
            self.imports.pending = None;
        }
        self.visible.clear();
        self.selected = None;
    }
}

#[derive(Default)]
struct DemoOwner {
    #[cfg(all(
        feature = "sample-import-host",
        not(any(feature = "native-local-host", feature = "native-search-smoke"))
    ))]
    import_backend: Option<imports::ImportBackend>,
    #[cfg(all(
        feature = "sample-otp-host",
        not(any(feature = "native-local-host", feature = "native-search-smoke"))
    ))]
    otp_backend: Option<otp::Provider>,
    vault: VaultService<(), BrowseCollection, ()>,
    session: Option<DemoSession>,
    document_ready: bool,
    #[cfg(feature = "native-local-host")]
    authenticating: Option<(u64, std::time::Instant)>,
}

#[derive(Default)]
struct DemoState {
    #[cfg(all(
        target_os = "macos",
        any(feature = "mac-quick-access", feature = "native-local-host")
    ))]
    power: mac::Gate,
    #[cfg(all(windows, feature = "win-observer-host"))]
    windows: windows::Gate,
    #[cfg(any(
        all(target_os = "linux", feature = "gnome-session"),
        all(test, feature = "native-local-host")
    ))]
    gate: Option<gnome_gate::Gate>,
    owner: Mutex<DemoOwner>,
    generation: AtomicU64,
    #[cfg(feature = "native-local-host")]
    backend: Option<local::Backend>,
}

impl DemoState {
    #[cfg(test)]
    fn ready_for_test() -> Self {
        let state = DemoState::default();
        #[cfg(all(windows, feature = "win-observer-host"))]
        state.windows.admit_for_test();
        #[cfg(all(
            target_os = "macos",
            any(feature = "mac-quick-access", feature = "native-local-host")
        ))]
        state.power.started();
        state
    }

    fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    fn advance(&self) {
        self.generation.fetch_add(1, Ordering::Release);
    }

    // Apply classified events under the same lock as synchronous replies.
    // The caller schedules renderer clearing only after this method returns.
    #[cfg(any(
        all(windows, feature = "win-observer-host"),
        all(test, feature = "native-local-host"),
        all(target_os = "linux", feature = "gnome-session"),
        all(
            target_os = "macos",
            any(feature = "mac-quick-access", feature = "native-local-host")
        )
    ))]
    fn process_lifecycle(
        &self,
        signal: deephatch_core::vault_service::VaultLifecycleEvent<'_>,
    ) -> bool {
        use deephatch_core::vault_service::VaultLifecycleOutcome;

        let Ok(mut owner) = self.owner.lock() else {
            return true;
        };
        if matches!(
            owner.vault.on_native_event(signal, &mut NoClipboard),
            VaultLifecycleOutcome::Ignored
        ) {
            return false;
        }
        owner.session = None;
        self.advance();
        true
    }

    fn session_allowed(&self) -> bool {
        #[cfg(all(
            target_os = "macos",
            any(feature = "mac-quick-access", feature = "native-local-host")
        ))]
        if !self.power.allowed() {
            return false;
        }
        #[cfg(all(windows, feature = "win-observer-host"))]
        if !self.windows.allowed() {
            return false;
        }
        #[cfg(any(
            all(target_os = "linux", feature = "gnome-session"),
            all(test, feature = "native-local-host")
        ))]
        if let Some(gate) = &self.gate {
            return !gate.blocked();
        }
        // An opted-in local backend must never fall back to focus alone.
        #[cfg(feature = "gnome-local-session")]
        if self.backend.is_some() {
            return false;
        }
        true
    }

    fn owner_for(&self, generation: u64, command: Command) -> Option<MutexGuard<'_, DemoOwner>> {
        let owner = self.owner.lock().ok()?;
        // A queued lock can always remove authority. Its optional non-null
        // session identifier is still checked by the owner.
        (matches!(command, Command::Lock)
            || (self.session_allowed() && generation == self.generation()))
        .then_some(owner)
    }
}

struct NoClipboard;

impl ConditionalClear<()> for NoClipboard {
    fn clear_if_current(&mut self, (): ()) -> ConditionalClearResult {
        ConditionalClearResult::Unavailable
    }
}

impl DemoOwner {
    fn lock(&mut self) {
        self.vault.lock(&mut NoClipboard);
        self.session = None;
    }

    fn document_started(&mut self) {
        self.document_ready = false;
        self.lock();
    }

    fn unlock(&mut self) -> Option<Value> {
        self.lock();
        #[cfg(feature = "native-search-smoke")]
        if smoke::BENCHMARK {
            let items = (0..10_000)
                .map(|n| BrowseItem::SecureNote {
                    id: format!("note-{n:05}"),
                    title: format!("Synthetic title {n:05}"),
                    notes: String::new(),
                })
                .collect();
            return self.publish_collection(BrowseCollection::try_new(items).ok()?);
        }
        let mut details: DemoDetails =
            serde_json::from_str(include_str!("../../dev/vaultwarden/demo-details.json")).ok()?;
        let fixture = serde_json::from_str::<Vec<FixtureItem>>(DATASET).ok()?;
        let items = fixture.into_iter().map(|row| row.into_browse(&mut details));
        // Extend only the offline sample. The live manifest remains five items.
        #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
        let items = items.chain([BrowseItem::Record {
            id: "synthetic-login".into(),
            title: "Sample login".into(),
            kind: RecordKind::SampleLogin,
            fields: vec![
                ("website".into(), "https://library.example.invalid".into()),
                ("username".into(), "river.reader".into()),
                ("password".into(), "fictional-owl-42".into()),
            ],
        }]);
        let collection = BrowseCollection::try_new(items.collect()).ok()?;
        self.publish_collection(collection)
    }

    fn publish_collection(&mut self, collection: BrowseCollection) -> Option<Value> {
        let mut nonce = [0_u8; 16];
        getrandom::fill(&mut nonce).ok()?;
        let token: String = nonce.iter().map(|byte| format!("{byte:02x}")).collect();

        let attempt = self.vault.begin_unlock()?;
        if !self.vault.finish_unlock(attempt, Some(())) {
            self.lock();
            return None;
        }
        let permit = self.vault.permit()?;
        if !self.vault.complete_sync(&permit, collection) {
            self.lock();
            return None;
        }
        let response = json!({ "session": &token });
        self.session = Some(DemoSession {
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            editable: Default::default(),
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            edit: None,
            #[cfg(all(
                feature = "sample-import-host",
                not(any(feature = "native-local-host", feature = "native-search-smoke"))
            ))]
            imports: Default::default(),
            #[cfg(feature = "native-local-host")]
            activity: std::time::Instant::now(),
            token,
            permit,
            visible: BTreeMap::new(),
            selected: None,
        });
        Some(response)
    }

    fn search(&mut self, token: &str, query: &str) -> Option<Value> {
        let active = self
            .session
            .as_mut()
            .filter(|session| session.token == token)?;
        #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
        {
            active.edit = None;
        }
        active.selected = None;
        active.visible.clear();
        if query.len() > MAX_TITLE_QUERY_BYTES {
            return None;
        }

        let mut result = None;
        let visible = &mut active.visible;
        let mut publish = |summaries: &[BrowseSummary<'_>]| {
            // Only the benchmark unlocks 10,000 items. Its initial blank browse
            // must fit the renderer bound without limiting indexed queries.
            #[cfg(feature = "native-search-smoke")]
            let summaries = if smoke::BENCHMARK && query.trim().is_empty() {
                &summaries[..summaries.len().min(32)]
            } else {
                summaries
            };
            let rows = summaries
                .iter()
                .map(|summary| {
                    visible.insert(summary.id.to_owned(), summary.selection.clone());
                    Summary {
                        id: summary.id,
                        title: summary.title,
                        kind: kind_name(summary.kind),
                    }
                })
                .collect::<Vec<_>>();
            result = serde_json::to_value(rows).ok();
        };
        if query.trim().is_empty() {
            self.vault
                .publish_browse_summaries(&active.permit, publish)
                .ok()?;
        } else {
            let request = self.vault.begin_title_search(&active.permit).ok()?;
            self.vault
                .publish_title_search(&request, query, 0, |page| publish(page.matches))
                .ok()?;
        }
        result
    }

    fn select(&mut self, token: &str, id: &str) -> Option<Value> {
        let active = self
            .session
            .as_mut()
            .filter(|session| session.token == token)?;
        #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
        {
            active.edit = None;
        }
        active.selected = active.visible.get_key_value(id).map(|(id, _)| id.clone());
        active.selected.as_ref()?;
        Some(Value::Null)
    }

    fn reveal(&self, token: &str, id: &str) -> Option<Value> {
        let session = self
            .session
            .as_ref()
            .filter(|session| session.token == token)?;
        reveal::selected(
            &self.vault,
            &session.permit,
            &session.visible,
            session.selected.as_deref(),
            id,
        )
    }

    fn lock_from_caller(&mut self, token: Option<&str>) -> Option<Value> {
        if let Some(token) = token {
            self.session
                .as_ref()
                .filter(|session| session.token == token)?;
        }
        self.lock();
        Some(Value::Null)
    }
}

#[derive(Clone, Copy)]
enum Command {
    Unlock,
    #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
    CreateNote,
    #[cfg(all(
        feature = "sample-import-host",
        not(any(feature = "native-local-host", feature = "native-search-smoke"))
    ))]
    Import(imports::Action),
    #[cfg(all(
        feature = "sample-otp-host",
        not(any(feature = "native-local-host", feature = "native-search-smoke"))
    ))]
    Totp,
    #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
    GeneratePassword,
    #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
    CreateRecord,
    #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
    Edit(edits::Action),
    Search,
    Select,
    Reveal,
    Lock,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnlockArgs {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchArgs {
    session: String,
    query: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemArgs {
    session: String,
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LockArgs {
    session: Option<String>,
}

impl Command {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "demo_unlock" => Self::Unlock,
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            "demo_create_note" => Self::CreateNote,
            #[cfg(all(
                feature = "sample-import-host",
                not(any(feature = "native-local-host", feature = "native-search-smoke"))
            ))]
            "demo_import_guide" => Self::Import(imports::Action::Guide),
            #[cfg(all(
                feature = "sample-import-host",
                not(any(feature = "native-local-host", feature = "native-search-smoke"))
            ))]
            "demo_import_preview" => Self::Import(imports::Action::Preview),
            #[cfg(all(
                feature = "sample-import-host",
                not(any(feature = "native-local-host", feature = "native-search-smoke"))
            ))]
            "demo_import_note" => Self::Import(imports::Action::Confirm),
            #[cfg(all(
                feature = "sample-otp-host",
                not(any(feature = "native-local-host", feature = "native-search-smoke"))
            ))]
            "demo_totp" => Self::Totp,
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            "demo_generate_password" => Self::GeneratePassword,
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            "demo_create_record" => Self::CreateRecord,
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            "demo_begin_edit" => Self::Edit(edits::Action::Begin),
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            "demo_cancel_edit" => Self::Edit(edits::Action::Cancel),
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            "demo_update_item" => Self::Edit(edits::Action::Update),
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            "demo_copy_note" => Self::Edit(edits::Action::CopyNote),
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            "demo_delete_item" => Self::Edit(edits::Action::Delete),
            "demo_search" => Self::Search,
            "demo_select" => Self::Select,
            "demo_reveal" => Self::Reveal,
            "demo_lock" => Self::Lock,
            _ => return None,
        })
    }

    fn run(self, owner: &mut DemoOwner, payload: &InvokeBody, focused: bool) -> Option<Value> {
        let InvokeBody::Json(body) = payload else {
            return None;
        };
        if !owner.document_ready || (!focused && !matches!(self, Self::Lock)) {
            return None;
        }
        match self {
            Self::Unlock => {
                UnlockArgs::deserialize(body).ok()?;
                owner.unlock()
            }
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            Self::CreateNote => owner.create_note(body),
            #[cfg(all(
                feature = "sample-import-host",
                not(any(feature = "native-local-host", feature = "native-search-smoke"))
            ))]
            Self::Import(action) => owner.import(action, body),
            #[cfg(all(
                feature = "sample-otp-host",
                not(any(feature = "native-local-host", feature = "native-search-smoke"))
            ))]
            Self::Totp => owner.totp(body),
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            Self::GeneratePassword => owner.generate_password(body),
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            Self::CreateRecord => owner.create_record(body),
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            Self::Edit(action) => owner.edit(action, body),
            Self::Search => {
                let args = SearchArgs::deserialize(body).ok()?;
                owner.search(&args.session, &args.query)
            }
            Self::Select => {
                let args = ItemArgs::deserialize(body).ok()?;
                owner.select(&args.session, &args.id)
            }
            Self::Reveal => {
                let args = ItemArgs::deserialize(body).ok()?;
                owner.reveal(&args.session, &args.id)
            }
            Self::Lock => {
                let args = LockArgs::deserialize(body).ok()?;
                owner.lock_from_caller(args.session.as_deref())
            }
        }
    }
}

fn handle_invoke(invoke: Invoke) -> bool {
    let Some(command) = Command::parse(invoke.message.command()) else {
        return false;
    };
    let webview = invoke.message.webview();
    let state = webview.state::<DemoState>();
    let generation = state.generation();
    // Reject a request received while blocked even if desktop unlock runs
    // before the main-thread callback. Recheck under the owner mutex too.
    #[cfg(all(target_os = "linux", feature = "gnome-session"))]
    let admitted = gnome::allows(&state);
    #[cfg(not(all(target_os = "linux", feature = "gnome-session")))]
    let admitted = state.session_allowed();
    if !matches!(command, Command::Lock) && !admitted {
        invoke.resolver.reject(DENIED);
        return true;
    }
    let reject = invoke.resolver.clone();
    if webview
        .run_on_main_thread(move || {
            let caller = invoke.message.webview_ref();
            if !is_main_packaged_webview(caller) {
                invoke.resolver.reject(DENIED);
                return;
            }
            let focused = caller.window().is_focused().unwrap_or(false);
            let state = caller.state::<DemoState>();
            #[cfg(feature = "native-local-host")]
            let focused = if state.backend.is_some() {
                let active = focused && local::active_application();
                local::enforce(caller.app_handle(), active);
                active
            } else {
                focused
            };
            #[cfg(feature = "native-local-host")]
            if let (Some(backend), Command::Unlock) = (state.backend, command) {
                local::begin(invoke, backend, generation, focused);
                return;
            }
            let Some(mut owner) = state.owner_for(generation, command) else {
                invoke.resolver.reject(DENIED);
                return;
            };
            // Commands and lifecycle events share the owner mutex. Respond here
            // instead of handing a session-bound value to an asynchronous task.
            if let Some(result) = command.run(&mut owner, invoke.message.payload(), focused) {
                if matches!(command, Command::Unlock | Command::Lock) {
                    state.advance();
                }
                #[cfg(feature = "native-local-host")]
                if matches!(command, Command::Search | Command::Select | Command::Reveal)
                    && let Some(session) = owner.session.as_mut()
                {
                    session.activity = std::time::Instant::now();
                }
                #[cfg(feature = "native-demo-smoke")]
                match command {
                    Command::Unlock => smoke::reset_signals(caller.app_handle()),
                    Command::Lock => smoke::signal(caller.app_handle(), smoke::COMMAND),
                    _ => {}
                }
                #[cfg(any(
                    all(windows, feature = "win-observer-host"),
                    all(
                        target_os = "macos",
                        any(feature = "mac-quick-access", feature = "native-local-host")
                    )
                ))]
                if !matches!(command, Command::Lock) && !state.session_allowed() {
                    owner.lock();
                    state.advance();
                    drop(owner);
                    invoke.resolver.reject(DENIED);
                    return;
                }
                invoke.resolver.resolve(result);
                drop(owner);
                if matches!(command, Command::Lock) {
                    let _ = caller.emit_to(MAIN_WINDOW_LABEL, LOCK_EVENT, ());
                }
            } else {
                invoke.resolver.reject(DENIED);
            }
        })
        .is_err()
    {
        reject.reject(DENIED);
    }
    true
}

fn revoke(app: &tauri::AppHandle, document_ended: bool) {
    #[cfg(feature = "native-demo-smoke")]
    if document_ended {
        smoke::signal(app, smoke::DOCUMENT);
    }
    let state = app.state::<DemoState>();
    if let Ok(mut owner) = state.owner.lock() {
        state.advance();
        if document_ended {
            owner.document_started();
        } else {
            owner.lock();
        }
    }
    let _ = app.emit_to(MAIN_WINDOW_LABEL, LOCK_EVENT, ());
}

#[cfg(all(windows, feature = "win-observer-host"))]
pub fn run_windows_sample(observer: windows::Observer) -> tauri::Result<()> {
    launch(
        DemoState {
            windows: windows::Gate::new(observer),
            ..DemoState::default()
        },
        tauri::generate_context!("native-demo/tauri.conf.json"),
    )
}

pub fn run() -> tauri::Result<()> {
    launch(
        DemoState::default(),
        tauri::generate_context!("native-demo/tauri.conf.json"),
    )
}

fn launch(state: DemoState, context: tauri::Context<tauri::Wry>) -> tauri::Result<()> {
    #[cfg(all(target_os = "linux", feature = "gnome-session"))]
    let state = DemoState {
        gate: Some(gnome_gate::Gate::default()),
        ..state
    };
    let builder = tauri::Builder::default()
        .manage(state)
        .invoke_handler(handle_invoke);
    #[cfg(feature = "native-demo-smoke")]
    let builder = builder.manage(smoke::SmokeState::default());
    builder
        .setup(|app| {
            #[cfg(feature = "native-demo-smoke")]
            smoke::arm_deadline(app.handle())?;
            let config = app
                .config()
                .app
                .windows
                .iter()
                .find(|window| window.label == MAIN_WINDOW_LABEL && !window.create)
                .ok_or("missing guarded demo window configuration")?;
            let window = WebviewWindowBuilder::from_config(app, config)?
                .on_navigation(allows_shell_document)
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .on_page_load(|window, payload| match payload.event() {
                    PageLoadEvent::Started => revoke(window.app_handle(), true),
                    PageLoadEvent::Finished if allows_shell_document(payload.url()) => {
                        if let Ok(mut owner) = window.state::<DemoState>().owner.lock() {
                            owner.document_ready = true;
                        }
                        #[cfg(feature = "native-demo-smoke")]
                        smoke::start(&window);
                    }
                    PageLoadEvent::Finished => revoke(window.app_handle(), true),
                });
            #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
            let window = window.initialization_script("window.__DEEPHATCH_SAMPLE_NOTES__ = true;");
            #[cfg(all(
                feature = "sample-import-host",
                not(any(feature = "native-local-host", feature = "native-search-smoke"))
            ))]
            let window = if app
                .state::<DemoState>()
                .owner
                .lock()
                .is_ok_and(|owner| owner.import_backend.is_some())
            {
                window.initialization_script("window.__DEEPHATCH_IMPORT__ = true;")
            } else {
                window
            };
            #[cfg(all(
                feature = "sample-otp-host",
                not(any(feature = "native-local-host", feature = "native-search-smoke"))
            ))]
            let window = if app
                .state::<DemoState>()
                .owner
                .lock()
                .is_ok_and(|owner| owner.otp_backend.is_some())
            {
                window.initialization_script("window.__DEEPHATCH_OTP__ = true;")
            } else {
                window
            };
            #[cfg(feature = "native-local-host")]
            let window = if app.state::<DemoState>().backend.is_some() {
                window.initialization_script(format!(
                    "window.__DEEPHATCH_LOCAL__ = true; window.__DEEPHATCH_IDLE__ = {};",
                    local::IDLE.as_secs()
                ))
            } else {
                window
            };
            #[cfg(all(
                target_os = "macos",
                any(feature = "mac-quick-access", feature = "native-local-host")
            ))]
            mac::observe_power(app.handle())?;
            #[cfg(all(target_os = "linux", feature = "gnome-session"))]
            gnome::observe(app.handle())?;
            #[cfg(all(target_os = "macos", feature = "mac-quick-access"))]
            let window = {
                let label = mac::install_shortcut(app.handle());
                window.initialization_script(format!(
                    "window.__DEEPHATCH_QUICK__ = {};",
                    json!(label)
                ))
            };
            #[cfg(feature = "native-demo-smoke")]
            let window = window.on_document_title_changed(smoke::document_title_changed);
            let _window = window.build()?;
            #[cfg(all(windows, feature = "win-observer-host"))]
            windows::start(app.handle())?;
            #[cfg(feature = "native-local-host")]
            if app.state::<DemoState>().backend.is_some() {
                local::start_guard(app.handle())?;
            }
            #[cfg(feature = "native-demo-smoke")]
            smoke::focus(&_window);
            Ok(())
        })
        .build(context)?
        .run(|app, event| match event {
            RunEvent::WindowEvent { label, event, .. } if label == MAIN_WINDOW_LABEL => match event
            {
                WindowEvent::Focused(false) => {
                    #[cfg(feature = "native-demo-smoke")]
                    smoke::signal(app, smoke::FOCUS);
                    revoke(app, false);
                    #[cfg(feature = "native-demo-smoke")]
                    smoke::focus_lost(app);
                }
                WindowEvent::CloseRequested { .. } => revoke(app, true),
                WindowEvent::Destroyed => {
                    #[cfg(all(
                        target_os = "macos",
                        any(feature = "mac-quick-access", feature = "native-local-host")
                    ))]
                    mac::shutdown(app);
                    #[cfg(all(windows, feature = "win-observer-host"))]
                    windows::shutdown(app);
                    #[cfg(all(target_os = "linux", feature = "gnome-local-session"))]
                    gnome::shutdown(app);
                    revoke(app, true);
                }
                _ => {}
            },
            #[cfg(all(
                target_os = "macos",
                any(feature = "mac-quick-access", feature = "native-local-host")
            ))]
            RunEvent::Exit => mac::shutdown(app),
            #[cfg(all(target_os = "linux", feature = "gnome-local-session"))]
            RunEvent::Exit => gnome::shutdown(app),
            #[cfg(all(windows, feature = "win-observer-host"))]
            RunEvent::Exit => windows::shutdown(app),
            RunEvent::Resumed => {
                #[cfg(feature = "native-demo-smoke")]
                smoke::signal(app, smoke::RESUME);
                revoke(app, false);
            }
            _ => {}
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORTH: &str = "synthetic-note-north";
    const SOUTH: &str = "synthetic-note-south";

    #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
    #[test]
    fn generator_requires_a_focused_document_and_live_sample_session() {
        let mut owner = DemoOwner::default();
        let session = owner.unlock().unwrap()["session"].clone();
        let args =
            json!({"session":session,"mode":"password","length":24,"digits":true,"symbols":true});
        let run = |owner: &mut DemoOwner, focused| {
            Command::parse("demo_generate_password")?.run(
                owner,
                &InvokeBody::Json(args.clone()),
                focused,
            )
        };
        assert!(run(&mut owner, true).is_none());
        owner.document_ready = true;
        assert!(run(&mut owner, false).is_none());
        let before = owner.search(session.as_str().unwrap(), "").unwrap();
        let value = run(&mut owner, true).unwrap();
        assert!(value.as_str().is_some_and(|s| s.len() == 24));
        assert_eq!(owner.search(session.as_str().unwrap(), "").unwrap(), before);
        owner.lock();
        assert!(run(&mut owner, true).is_none());
        owner.unlock().unwrap();
        assert!(run(&mut owner, true).is_none());
    }

    #[cfg(not(feature = "sample-otp-host"))]
    #[test]
    fn otp_requires_the_separate_feature() {
        assert!(Command::parse("demo_totp").is_none());
    }

    #[cfg(any(feature = "native-local-host", feature = "native-search-smoke"))]
    #[test]
    fn creation_is_absent_from_read_only_builds() {
        assert!(Command::parse("demo_totp").is_none());
        assert!(Command::parse("demo_create_note").is_none());
        assert!(Command::parse("demo_create_record").is_none());
        assert!(Command::parse("demo_generate_password").is_none());
        for name in [
            "demo_begin_edit",
            "demo_cancel_edit",
            "demo_update_item",
            "demo_copy_note",
            "demo_delete_item",
        ] {
            assert!(Command::parse(name).is_none());
        }
    }

    fn token(owner: &mut DemoOwner) -> String {
        owner.unlock().unwrap()["session"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn command(owner: &mut DemoOwner, cmd: Command, body: Value, focused: bool) -> Option<Value> {
        cmd.run(owner, &InvokeBody::Json(body), focused)
    }

    #[test]
    fn all_demo_commands_require_the_packaged_ready_document_and_active_focus() {
        let mut owner = DemoOwner::default();
        assert!(owner.vault.permit().is_none());
        assert!(Command::parse("demo_arbitrary").is_none());
        assert!(command(&mut owner, Command::Unlock, json!({}), true).is_none());
        owner.document_ready = true;
        assert!(command(&mut owner, Command::Unlock, json!({}), false).is_none());
        assert!(
            command(
                &mut owner,
                Command::Unlock,
                json!({"origin":"tauri://localhost"}),
                true
            )
            .is_none()
        );
        assert!(
            Command::Unlock
                .run(&mut owner, &InvokeBody::Raw(vec![]), true)
                .is_none()
        );
        let session = command(&mut owner, Command::Unlock, json!({}), true).unwrap()["session"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(
            command(
                &mut owner,
                Command::Search,
                json!({"session":session,"query":""}),
                false
            )
            .is_none()
        );
        assert!(command(&mut owner, Command::Lock, json!({"session":null}), false).is_some());
        assert!(owner.vault.permit().is_none());
    }

    #[test]
    fn queued_unlock_cannot_cross_a_native_revocation() {
        let state = DemoState::ready_for_test();
        let scheduled = state.generation();
        {
            let mut owner = state.owner_for(scheduled, Command::Unlock).unwrap();
            owner.document_ready = true;
            token(&mut owner);
            state.advance();
        }
        assert!(state.owner_for(scheduled, Command::Unlock).is_none());
        {
            let mut owner = state.owner_for(scheduled, Command::Lock).unwrap();
            assert!(command(&mut owner, Command::Lock, json!({"session":null}), false).is_some());
            assert!(owner.vault.permit().is_none());
        }
        assert!(
            state
                .owner_for(state.generation(), Command::Unlock)
                .is_some()
        );
    }

    #[test]
    fn exact_fixture_summaries_and_duplicate_titles_reveal_only_the_selected_note() {
        let mut owner = DemoOwner::default();
        let session = token(&mut owner);
        assert!(owner.select(&session, NORTH).is_none());
        assert!(owner.reveal(&session, NORTH).is_none());
        let summaries = owner.search(&session, "").unwrap();
        let offline = !cfg!(any(
            feature = "native-local-host",
            feature = "native-search-smoke"
        ));
        assert_eq!(
            summaries.as_array().unwrap().len(),
            if offline { 6 } else { 5 }
        );
        assert_eq!(
            summaries
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| row["kind"] == "sample_login")
                .count(),
            usize::from(offline)
        );
        assert!(
            summaries
                .as_array()
                .unwrap()
                .iter()
                .all(|row| row.as_object().unwrap().len() == 3)
        );
        assert!(!summaries.to_string().contains("Synthetic detail"));

        let matches = owner.search(&session, "  SHARED   ").unwrap();
        assert_eq!(
            matches,
            json!([
                {"id":NORTH,"title":"Shared title","kind":"secure_note"},
                {"id":SOUTH,"title":"Shared title","kind":"secure_note"}
            ])
        );
        owner.select(&session, NORTH).unwrap();
        assert!(owner.reveal(&session, SOUTH).is_none());
        assert_eq!(
            owner.reveal(&session, NORTH).unwrap()["note"],
            "Synthetic detail for the north note."
        );
        owner.select(&session, SOUTH).unwrap();
        assert!(owner.reveal(&session, NORTH).is_none());
        assert_eq!(
            owner.reveal(&session, SOUTH).unwrap()["note"],
            "Synthetic detail for the south note."
        );
    }

    #[cfg(not(any(feature = "native-local-host", feature = "native-search-smoke")))]
    #[test]
    fn sample_login_is_searchable_only_by_title_and_revokes_on_lock() {
        use deephatch_core::vault_browse::{BrowseItemKind, UnsupportedItemKind};
        const ID: &str = "synthetic-login";
        let mut owner = DemoOwner::default();
        let session = token(&mut owner);
        assert_ne!(
            kind_name(BrowseItemKind::Unsupported(UnsupportedItemKind::Login)),
            "sample_login"
        );
        for needle in [
            "library.example.invalid",
            "river.reader",
            "fictional-owl-42",
        ] {
            assert_eq!(owner.search(&session, needle).unwrap(), json!([]));
        }
        assert_eq!(
            owner.search(&session, "LOGIN").unwrap(),
            json!([{"id":ID,"title":"Sample login","kind":"sample_login"}])
        );
        assert!(owner.reveal(&session, ID).is_none());
        owner.select(&session, ID).unwrap();
        let detail = owner.reveal(&session, ID).unwrap();
        assert_eq!(
            detail["fields"],
            json!([
                {"label":"Website","value":"https://library.example.invalid"},
                {"label":"Username","value":"river.reader"},
                {"label":"Password","value":"fictional-owl-42"}
            ])
        );
        owner.search(&session, "").unwrap();
        assert!(owner.reveal(&session, ID).is_none());
        owner.select(&session, ID).unwrap();
        owner.lock();
        assert!(owner.reveal(&session, ID).is_none());
        let next = token(&mut owner);
        assert!(owner.reveal(&next, ID).is_none());
    }

    #[test]
    fn empty_records_never_inherit_demo_values() {
        let mut owner = DemoOwner::default();
        for kind in [RecordKind::Card, RecordKind::Identity] {
            let collection = BrowseCollection::try_new(vec![BrowseItem::Record {
                id: "synthetic-card".into(),
                title: "Sample card".into(),
                kind,
                fields: vec![],
            }])
            .unwrap();
            let response = owner.publish_collection(collection).unwrap();
            let session = response["session"].as_str().unwrap();
            owner.search(session, "").unwrap();
            owner.select(session, "synthetic-card").unwrap();
            let detail = owner.reveal(session, "synthetic-card").unwrap();
            assert_eq!(detail["fields"], json!([]));
            assert_eq!(detail["note"], "");
            owner.lock();
            assert!(owner.reveal(session, "synthetic-card").is_none());
        }
    }

    #[test]
    fn only_selected_details_are_revealed_and_search_revokes_them() {
        let mut owner = DemoOwner::default();
        let session = token(&mut owner);
        for (id, key, value, count) in [
            ("synthetic-card", "Number", "0000000000000000", 6),
            ("synthetic-identity", "Email", "alex@example.invalid", 10),
        ] {
            let summaries = owner.search(&session, "").unwrap();
            assert!(!summaries.to_string().contains(value));
            assert!(owner.reveal(&session, id).is_none());
            owner.select(&session, id).unwrap();
            let detail = owner.reveal(&session, id).unwrap();
            assert_eq!(detail["note"], "");
            let fields = detail["fields"].as_array().unwrap();
            assert_eq!(fields.len(), count);
            assert!(fields.contains(&json!({"label":key,"value":value})));
            assert_eq!(owner.search(&session, value).unwrap(), json!([]));
            assert!(owner.reveal(&session, id).is_none());
        }
        owner.search(&session, "").unwrap();
        owner.select(&session, "synthetic-card").unwrap();
        let matches = owner.search(&session, "  CAFÉ  ").unwrap();
        assert_eq!(matches[0]["id"], "synthetic-note-unicode");
        assert!(owner.reveal(&session, "synthetic-card").is_none());
        assert!(owner.select(&session, "synthetic-card").is_none());
        assert!(
            owner
                .search(&session, "Sample detail")
                .unwrap()
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(
            owner
                .search(&session, &"a".repeat(MAX_TITLE_QUERY_BYTES + 1))
                .is_none()
        );
    }

    #[test]
    fn repeat_unlock_and_reload_revoke_old_tokens_and_native_selections() {
        let mut owner = DemoOwner {
            document_ready: true,
            ..DemoOwner::default()
        };
        let first = token(&mut owner);
        owner.search(&first, "").unwrap();
        owner.select(&first, NORTH).unwrap();
        let second = token(&mut owner);
        assert_ne!(first, second);
        assert!(owner.reveal(&first, NORTH).is_none());
        assert!(owner.search(&first, "").is_none());
        assert!(owner.lock_from_caller(Some(&first)).is_none());
        assert!(owner.reveal(&second, NORTH).is_none());
        owner.search(&second, "").unwrap();
        owner.select(&second, NORTH).unwrap();
        owner.document_started();
        assert!(!owner.document_ready);
        assert!(owner.reveal(&second, NORTH).is_none());
        assert!(owner.vault.permit().is_none());
    }
}
