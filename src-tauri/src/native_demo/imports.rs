//! The optional wrapper supplies only built-in synthetic sources.
use super::*;

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ImportSource {
    OnePassword,
    Bitwarden,
    Archive,
}

#[derive(Clone, Copy)]
pub(super) enum Action {
    Guide,
    Preview,
    Confirm,
}

/// Fixed codes only. The provider cannot borrow values from decoded records here.
#[derive(Serialize)]
pub struct ImportRow {
    pub collision: bool,
    pub ordinal: usize,
    pub kind: &'static str,
    pub mapping: &'static str,
    pub omissions: Vec<&'static str>,
}

/// Static sample copy only. Never populate these fields from a vault or export.
#[derive(Serialize)]
pub struct GuideExample {
    pub label: &'static str,
    pub value: &'static str,
}

#[derive(Serialize)]
pub struct GuideCategory {
    pub examples: Vec<GuideExample>,
    pub label: &'static str,
    pub display: &'static str,
    pub creation: &'static str,
    pub preservation: &'static str,
    pub backend: &'static str,
    pub action: &'static str,
}

#[derive(Serialize)]
pub struct GuideCheck {
    pub label: &'static str,
    pub action: &'static str,
}

#[derive(Serialize)]
pub struct ImportGuide {
    pub categories: Vec<GuideCategory>,
    pub checks: Vec<GuideCheck>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GuideRequest<'a> {
    session: &'a str,
}

/// Values cross only the native adapter after a specific eligible row is confirmed.
pub enum ImportItem {
    Login {
        title: String,
        website: String,
        username: String,
        password: String,
    },
    SecureNote {
        title: String,
        notes: String,
    },
    Card {
        title: String,
        holder: String,
        digits: String,
        month: String,
        year: String,
    },
    Identity {
        title: String,
        first: String,
        last: String,
        alias: String,
    },
}

#[derive(Clone, Copy)]
enum Eligible {
    Login,
    SecureNote,
    Card,
    Identity,
}

impl ImportRow {
    fn eligible(&self, source: ImportSource) -> Option<Eligible> {
        if !self.omissions.is_empty() {
            return None;
        }
        match (source, self.ordinal, self.kind, self.mapping) {
            (ImportSource::Archive, 1 | 2, "secure_note", "secure_note") => {
                Some(Eligible::SecureNote)
            }
            (ImportSource::Archive, 4, "login", "login") => Some(Eligible::Login),
            (ImportSource::Archive, ..) => None,
            (ImportSource::OnePassword, 1, "secure_note", "secure_note")
            | (ImportSource::Bitwarden, 2, "secure_note", "secure_note") => {
                Some(Eligible::SecureNote)
            }
            (_, 5, "card", "card") => Some(Eligible::Card),
            (_, 6, "identity", "identity") => Some(Eligible::Identity),
            (_, 7, "login", "login") => Some(Eligible::Login),
            _ => None,
        }
    }
}

#[derive(Serialize)]
struct Status {
    #[serde(flatten)]
    row: ImportRow,
    imported: bool,
}

pub type ArchiveApproval = Box<dyn FnOnce(usize) -> Option<ImportItem> + Send>;

#[derive(Clone, Copy)]
pub struct ImportBackend {
    pub archive: fn(&dyn Fn(&str) -> bool) -> Option<(bool, bool, ArchiveApproval)>,
    pub guide: fn() -> ImportGuide,
    pub preview: fn(ImportSource, &dyn Fn(&str) -> bool) -> Option<Vec<ImportRow>>,
    pub item: fn(ImportSource, usize) -> Option<ImportItem>,
}

pub fn run_sample_import(backend: ImportBackend) -> tauri::Result<()> {
    launch(
        DemoState {
            owner: Mutex::new(DemoOwner {
                import_backend: Some(backend),
                ..Default::default()
            }),
            ..Default::default()
        },
        tauri::generate_context!("native-demo/tauri.conf.json"),
    )
}

pub(super) struct Pending {
    archive: Option<ArchiveApproval>,
    source: ImportSource,
    nonce: String,
    available: BTreeMap<usize, (Eligible, bool)>,
}

#[derive(Default)]
pub(super) struct SessionImports {
    pub(super) pending: Option<Pending>,
    imported: std::collections::BTreeSet<(ImportSource, usize)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Preview<'a> {
    session: &'a str,
    source: ImportSource,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirm<'a> {
    session: &'a str,
    source: ImportSource,
    preview: &'a str,
    // Inspect the borrowed JSON array after consuming the matching nonce.
    #[serde(rename = "ordinals")]
    _ordinals: serde::de::IgnoredAny,
    #[serde(rename = "keepBoth", default)]
    _keep_both: Option<serde::de::IgnoredAny>,
}

impl DemoOwner {
    pub(super) fn import(&mut self, action: Action, body: &Value) -> Option<Value> {
        let backend = self.import_backend?;
        if !body.is_object() {
            return None;
        }
        match action {
            Action::Guide => {
                let GuideRequest { session } = GuideRequest::deserialize(body).ok()?;
                let active = self.session.as_ref().filter(|s| s.token == session)?;
                self.vault.with_session(&active.permit, |_, _| ())?;
                Some(json!((backend.guide)()))
            }
            Action::Preview => {
                let Preview { session, source } = Preview::deserialize(body).ok()?;
                let active = self.session.as_mut().filter(|s| s.token == session)?;
                self.vault.with_session(&active.permit, |_, _| ())?;
                active.imports.pending = None;
                let mut archive = None;
                let rows = self.vault.with_session(&active.permit, |_, index| {
                    let vault = index?;
                    let matches = |title: &str| vault.has_matching_title(title);
                    if source == ImportSource::Archive {
                        let (note_match, login_match, approval) = (backend.archive)(&matches)?;
                        archive = Some(approval);
                        return Some(
                            [
                                ("secure_note", note_match, None),
                                ("secure_note", note_match, None),
                                ("secure_note", false, Some("inactive")),
                                ("login", login_match, None),
                                ("login", false, Some("history")),
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(index, (kind, collision, blocked))| ImportRow {
                                ordinal: index + 1,
                                kind,
                                collision,
                                mapping: if blocked.is_some() { "review" } else { kind },
                                omissions: blocked.into_iter().collect(),
                            })
                            .collect(),
                        );
                    }
                    (backend.preview)(source, &matches)
                })??;
                if source != ImportSource::Archive && rows.len() != 7 {
                    return None;
                }
                let mut available = BTreeMap::new();
                let mut statuses = Vec::with_capacity(rows.len());
                for (index, mut row) in rows.into_iter().enumerate() {
                    if row.ordinal != index + 1 {
                        return None;
                    }
                    let imported = active.imports.imported.contains(&(source, row.ordinal));
                    if !imported && let Some(kind) = row.eligible(source) {
                        available.insert(row.ordinal, (kind, row.collision));
                    } else {
                        row.collision = false;
                    }
                    statuses.push(Status { row, imported });
                }
                let mut preview = String::new();
                if !available.is_empty() {
                    let mut nonce = [0_u8; 16];
                    getrandom::fill(&mut nonce).ok()?;
                    preview = format!("{:032x}", u128::from_be_bytes(nonce));
                    active.imports.pending = Some(Pending {
                        archive,
                        source,
                        nonce: preview.clone(),
                        available,
                    });
                }
                Some(json!({"rows": statuses, "preview": preview}))
            }
            Action::Confirm => {
                let Confirm {
                    session,
                    source,
                    preview,
                    ..
                } = Confirm::deserialize(body).ok()?;
                let active = self.session.as_mut().filter(|s| s.token == session)?;
                self.vault.with_session(&active.permit, |_, _| ())?;
                let pending = active.imports.pending.as_ref()?;
                if source != pending.source || preview != pending.nonce {
                    return None;
                }
                // One matching confirmation consumes the nonce even on failure.
                let mut pending = active.imports.pending.take()?;
                let ordinals = body.get("ordinals")?.as_array()?;
                if source == ImportSource::Archive && ordinals.len() != 1 {
                    // Closing this preview consumes its exact outstanding nonce.
                    return (ordinals.is_empty() && body.get("keepBoth")?.as_array()?.is_empty())
                        .then(|| json!([]));
                }
                if !(1..=4).contains(&ordinals.len()) {
                    return None;
                }
                let mut selection = Vec::with_capacity(ordinals.len());
                for value in ordinals {
                    let ordinal = usize::try_from(value.as_u64()?).ok()?;
                    // Removal rejects duplicates before calling any provider.
                    selection.push((ordinal, pending.available.remove(&ordinal)?));
                }
                let consent = body.get("keepBoth")?.as_array()?;
                if consent.len() > selection.len() {
                    return None;
                }
                let mut required: std::collections::BTreeSet<_> = selection
                    .iter()
                    .filter_map(|(ordinal, (_, collision))| collision.then_some(*ordinal))
                    .collect();
                for value in consent {
                    if !required.remove(&usize::try_from(value.as_u64()?).ok()?) {
                        return None;
                    }
                }
                if !required.is_empty() {
                    return None;
                }
                let mut records = Vec::with_capacity(selection.len());
                let mut ids = Vec::with_capacity(selection.len());
                for &(ordinal, (expected, collision)) in &selection {
                    let item = if source == ImportSource::Archive {
                        (pending.archive.take()?)(ordinal)?
                    } else {
                        (backend.item)(source, ordinal)?
                    };
                    let title = match &item {
                        ImportItem::SecureNote { title, .. }
                        | ImportItem::Login { title, .. }
                        | ImportItem::Card { title, .. }
                        | ImportItem::Identity { title, .. } => title,
                    };
                    if self.vault.with_session(&active.permit, |_, index| {
                        Some(index?.has_matching_title(title))
                    })?? != collision
                    {
                        return None;
                    }
                    let (id, record) = prepare(expected, item)?;
                    records.push(record);
                    ids.push(id);
                }
                let next = self.vault.with_session(&active.permit, |_, index| {
                    index?.with_added_items(records, 25)
                })??;
                if !self.vault.complete_sync(&active.permit, next) {
                    return None;
                }
                active.editable.extend(ids.iter().cloned());
                active
                    .imports
                    .imported
                    .extend(selection.into_iter().map(|(ordinal, _)| (source, ordinal)));
                active.invalidate_after_change();
                Some(Value::Array(ids.into_iter().map(Value::String).collect()))
            }
        }
    }
}

fn prepare(expected: Eligible, item: ImportItem) -> Option<(String, BrowseItem)> {
    let mut nonce = [0_u8; 16];
    getrandom::fill(&mut nonce).ok()?;
    let prefix = if matches!(expected, Eligible::SecureNote) {
        "session-note"
    } else {
        "session-record"
    };
    let id = format!("{prefix}-{:032x}", u128::from_be_bytes(nonce));
    let record = match (expected, item) {
        (
            Eligible::Login,
            ImportItem::Login {
                title,
                website,
                username,
                password,
            },
        ) => records::validated_record(
            id.clone(),
            &title,
            records::Draft::SampleLogin {
                website: &website,
                username: &username,
                password: &password,
            },
        )?,
        (Eligible::SecureNote, ImportItem::SecureNote { title, notes }) => {
            if !notes::valid_note(&title, &notes) {
                return None;
            }
            BrowseItem::SecureNote {
                id: id.clone(),
                title: title.trim().to_owned(),
                notes,
            }
        }
        (
            Eligible::Card,
            ImportItem::Card {
                title,
                holder,
                digits,
                month,
                year,
            },
        ) => records::validated_record(
            id.clone(),
            &title,
            records::Draft::Card {
                holder: &holder,
                digits: &digits,
                month: &month,
                year: &year,
            },
        )?,
        (
            Eligible::Identity,
            ImportItem::Identity {
                title,
                first,
                last,
                alias,
            },
        ) => records::validated_record(
            id.clone(),
            &title,
            records::Draft::Identity {
                first: &first,
                last: &last,
                alias: &alias,
            },
        )?,
        _ => return None,
    };
    Some((id, record))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREVIEW: &str = "demo_import_preview";
    const NOTE: &str = "demo_import_note";

    fn run(owner: &mut DemoOwner, command: &str, body: Value) -> Option<Value> {
        Command::parse(command)?.run(owner, &InvokeBody::Json(body), true)
    }

    fn opened() -> (DemoOwner, String) {
        let mut owner = DemoOwner {
            document_ready: true,
            import_backend: Some(mixed()),
            ..DemoOwner::default()
        };
        let session = owner.unlock().unwrap()["session"]
            .as_str()
            .unwrap()
            .to_owned();
        (owner, session)
    }

    fn preview(owner: &mut DemoOwner, session: &str, source: &str) -> Value {
        let report = run(owner, PREVIEW, json!({"session":session,"source":source})).unwrap();
        let ordinal = if source == "bitwarden" { 2usize } else { 1 };
        assert_eq!(report["rows"][ordinal - 1]["imported"], false);
        assert_eq!(report["preview"].as_str().unwrap().len(), 32);
        assert!(!report.to_string().contains("Private example"));
        assert!(!report.to_string().contains("Sample note"));
        json!({"session":session,"source":source,"preview":report["preview"],"ordinals":[ordinal],"keepBoth":[]})
    }

    fn mixed() -> ImportBackend {
        ImportBackend {
            archive: |matches| {
                Some((
                    matches("Twin"),
                    matches("Mountain"),
                    Box::new(|ordinal| {
                        if ordinal == 4 {
                            return Some(ImportItem::Login {
                                title: "Mountain".into(),
                                website: "lodge".into(),
                                username: "guest.sample".into(),
                                password: "fictional-only".into(),
                            });
                        }
                        Some(ImportItem::SecureNote {
                            title: "Twin".into(),
                            notes: format!("Fictional {ordinal}"),
                        })
                    }),
                ))
            },
            preview: |source, matches| {
                let mut template = [
                    ("secure_note", "secure_note", vec![]),
                    (
                        "login",
                        "review",
                        vec!["credentials", "history", "hotp", "passkey"],
                    ),
                    ("identity", "unsupported", vec!["unsupported_type"]),
                    ("secure_note", "review", vec!["files"]),
                    ("card", "card", vec![]),
                    ("identity", "identity", vec![]),
                    ("login", "login", vec![]),
                ];
                if source == ImportSource::Bitwarden {
                    template[1].2 = vec!["credentials", "totp", "passkey"];
                    template.swap(0, 1);
                    template.swap(2, 3);
                }
                Some(
                    template
                        .into_iter()
                        .enumerate()
                        .map(|(i, (kind, mapping, omissions))| ImportRow {
                            ordinal: i + 1,
                            collision: match mapping {
                                "secure_note" => matches("Sample note"),
                                "card" => matches("Card"),
                                "identity" => matches("Identity"),
                                "login" => matches("Private Login"),
                                _ => false,
                            },
                            kind,
                            mapping,
                            omissions,
                        })
                        .collect(),
                )
            },
            item: |_, ordinal| {
                Some(match ordinal {
                    1 | 2 => ImportItem::SecureNote {
                        title: "Sample note".into(),
                        notes: "Private example".into(),
                    },
                    5 => ImportItem::Card {
                        title: "Card".into(),
                        holder: "Sample".into(),
                        digits: "0035".into(),
                        month: "04".into(),
                        year: "2030".into(),
                    },
                    6 => ImportItem::Identity {
                        title: "Identity".into(),
                        first: "Name".into(),
                        last: "Example".into(),
                        alias: "sample".into(),
                    },
                    7 => ImportItem::Login {
                        title: "Private Login".into(),
                        website: "demo-site".into(),
                        username: "alias.demo".into(),
                        password: "synthetic-only".into(),
                    },
                    _ => panic!("blocked row reached provider"),
                })
            },
            guide: || ImportGuide {
                categories: vec![],
                checks: vec![],
            },
        }
    }

    #[test]
    fn archive_decisions_are_scoped_single_use_and_never_overwrite_twins() {
        let (mut owner, session) = opened();
        let source = "archive";
        let first = preview(&mut owner, &session, source);
        let second = preview(&mut owner, &session, source);
        assert!(run(&mut owner, NOTE, first).is_none());
        let mut wrong = second.clone();
        wrong["source"] = json!("one_password");
        assert!(run(&mut owner, NOTE, wrong).is_none());
        let mut cancel = second.clone();
        cancel["ordinals"] = json!([]);
        assert_eq!(run(&mut owner, NOTE, cancel), Some(json!([])));
        assert!(run(&mut owner, NOTE, second).is_none());
        for invalid in [json!([1, 2]), json!([3]), json!([5])] {
            let mut request = preview(&mut owner, &session, source);
            request["ordinals"] = invalid;
            assert!(run(&mut owner, NOTE, request).is_none());
        }
        let mut request = preview(&mut owner, &session, source);
        request["ordinals"] = json!([2]);
        let second = run(&mut owner, NOTE, request.clone()).unwrap();
        assert!(run(&mut owner, NOTE, request).is_none());
        let request = preview(&mut owner, &session, source);
        assert!(run(&mut owner, NOTE, request).is_none());
        let mut request = preview(&mut owner, &session, source);
        request["keepBoth"] = json!([1]);
        let first = run(&mut owner, NOTE, request).unwrap();
        assert_ne!(first, second);
        let visible = owner.search(&session, "Twin").unwrap();
        assert_eq!(visible.as_array().unwrap().len(), 2);
        assert!(!visible.to_string().contains("Fictional"));
        for (response, body) in [(first, "Fictional 1"), (second, "Fictional 2")] {
            let id = response[0].as_str().unwrap();
            owner.select(&session, id).unwrap();
            assert!(owner.reveal(&session, id).unwrap()["note"] == body);
        }
        owner.lock();
        let fresh = owner.unlock().unwrap()["session"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(owner.search(&fresh, "Twin"), Some(json!([])));
        let stale = preview(&mut owner, &fresh, source);
        owner.lock();
        owner.unlock().unwrap();
        assert!(run(&mut owner, NOTE, stale).is_none());
    }

    #[test]
    fn archive_login_requires_its_own_consent_preserves_neighbor_and_locks() {
        let (mut owner, session) = opened();
        let old = owner
            .insert_note(&session, "mountain", "original content")
            .unwrap();
        let request = |owner: &mut DemoOwner| {
            let report = run(
                owner,
                PREVIEW,
                json!({"session":session,"source":"archive"}),
            )
            .unwrap();
            let rows = &report["rows"];
            assert!(rows[0]["collision"] == false && rows[3]["collision"] == true);
            assert_eq!(rows[4]["omissions"], json!(["history"]));
            for value in ["Mountain", "lodge", "guest.sample", "fictional-only"] {
                assert!(!report.to_string().contains(value));
            }
            json!({"session":session,"source":"archive","preview":report["preview"],"ordinals":[4],"keepBoth":[4]})
        };
        for consent in [json!([]), json!([1]), json!([4, 4])] {
            let mut args = request(&mut owner);
            args["keepBoth"] = consent;
            assert!(run(&mut owner, NOTE, args).is_none());
        }
        let args = request(&mut owner);
        let ids = run(&mut owner, NOTE, args.clone()).unwrap();
        assert!(run(&mut owner, NOTE, args).is_none());
        let id = ids[0].as_str().unwrap();
        let shown = owner.search(&session, "Mountain").unwrap();
        assert_eq!(shown.as_array().unwrap().len(), 2);
        assert!(!shown.to_string().contains("fictional-only"));
        assert!(owner.reveal(&session, id).is_none());
        owner.select(&session, id).unwrap();
        let fields = &owner.reveal(&session, id).unwrap()["fields"];
        assert!(
            fields[0]["value"] == "https://lodge.example.invalid"
                && fields[1]["value"] == "guest.sample"
                && fields[2]["value"] == "fictional-only"
        );
        let original = old.as_str().unwrap();
        owner.select(&session, original).unwrap();
        assert!(owner.reveal(&session, original).unwrap()["note"] == "original content");
        owner.lock();
        assert!(owner.reveal(&session, id).is_none());
        let fresh = owner.unlock().unwrap();
        assert_eq!(
            owner.search(fresh["session"].as_str().unwrap(), "Mountain"),
            Some(json!([]))
        );
    }

    #[test]
    fn collisions_require_exact_consent_and_never_replace_existing_items() {
        let (mut owner, session) = opened();
        let old = owner
            .insert_note(&session, "  cArD  ", "original content")
            .unwrap();
        owner
            .insert_note(&session, "PRIVATE LOGIN", "other content")
            .unwrap();
        let before = owner.search(&session, "").unwrap();
        let query = json!({"session":session,"source":"one_password"});
        let request = |owner: &mut DemoOwner| {
            owner.search(&session, "no visible records").unwrap();
            let report = run(owner, PREVIEW, query.clone()).unwrap();
            for row in report["rows"].as_array().unwrap() {
                assert_eq!(
                    row["collision"],
                    matches!(row["ordinal"].as_u64(), Some(5 | 7))
                );
            }
            for hidden in [
                "original content",
                "PRIVATE LOGIN",
                "cArD",
                old.as_str().unwrap(),
            ] {
                assert!(!report.to_string().contains(hidden));
            }
            json!({"session":session,"source":"one_password","preview":report["preview"],"ordinals":[1,5,7]})
        };
        for invalid in [
            None,
            Some(json!([])),
            Some(json!([5])),
            Some(json!([5, 5, 7])),
            Some(json!([5, 7, 1])),
            Some(json!([5, 7, 6])),
            Some(json!([5, "7"])),
            Some(json!(true)),
            Some(json!(null)),
        ] {
            let mut args = request(&mut owner);
            if let Some(value) = invalid {
                args["keepBoth"] = value;
            }
            assert!(run(&mut owner, NOTE, args.clone()).is_none());
            args["keepBoth"] = json!([7, 5]);
            assert!(run(&mut owner, NOTE, args).is_none());
            assert_eq!(owner.search(&session, "").unwrap(), before);
            assert!(owner.session.as_ref().unwrap().imports.imported.is_empty());
        }
        let mut args = request(&mut owner);
        args["ordinals"] = json!([1, 5]);
        args["keepBoth"] = json!([7, 5]);
        assert!(run(&mut owner, NOTE, args).is_none());
        let mut args = request(&mut owner);
        args["keepBoth"] = json!([7, 5]);
        let added = run(&mut owner, NOTE, args.clone()).unwrap();
        assert_eq!(added.as_array().unwrap().len(), 3);
        assert!(run(&mut owner, NOTE, args).is_none());
        assert_eq!(
            owner
                .search(&session, "")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            before.as_array().unwrap().len() + 3
        );
        owner.select(&session, old.as_str().unwrap()).unwrap();
        assert_eq!(
            owner.reveal(&session, old.as_str().unwrap()).unwrap()["note"],
            "original content"
        );
        let report = run(&mut owner, PREVIEW, query).unwrap();
        assert!(
            report["rows"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["collision"] == false)
        );
        owner.lock();
        let next = owner.unlock().unwrap()["session"].clone();
        let fresh = run(
            &mut owner,
            PREVIEW,
            json!({"session":next,"source":"one_password"}),
        )
        .unwrap();
        assert!(
            fresh["rows"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["collision"] == false && r["imported"] == false)
        );
    }

    #[test]
    fn conflict_recheck_rejects_both_directions_even_if_preview_survived_snapshot_replacement() {
        for existed in [false, true] {
            let (mut owner, session) = opened();
            let active = owner.session.as_ref().unwrap();
            let original = owner
                .vault
                .with_session(&active.permit, |_, index| {
                    index.unwrap().with_added_note(
                        "isolated".into(),
                        "Other".into(),
                        "Body".into(),
                        25,
                    )
                })
                .unwrap()
                .unwrap();
            if existed {
                owner.insert_note(&session, "card", "Existing").unwrap();
            }
            let mut args = preview(&mut owner, &session, "one_password");
            args["ordinals"] = json!([1, 5]);
            if existed {
                args["keepBoth"] = json!([5]);
            }
            // Bypass normal mutation invalidation to exercise the independent recheck.
            let active = owner.session.as_ref().unwrap();
            let replacement = if existed {
                original
            } else {
                original
                    .with_added_note("late".into(), "CARD".into(), "Body".into(), 25)
                    .unwrap()
            };
            assert!(owner.vault.complete_sync(&active.permit, replacement));
            let before = owner.search(&session, "").unwrap();
            assert!(run(&mut owner, NOTE, args).is_none());
            assert_eq!(owner.search(&session, "").unwrap(), before);
            assert!(owner.session.as_ref().unwrap().imports.imported.is_empty());
        }
    }

    #[test]
    fn all_subsets_commit_in_request_order_and_reject_replay() {
        for (source, note) in [("one_password", 1), ("bitwarden", 2)] {
            for mask in 1..16 {
                let (mut owner, session) = opened();
                let mut args = preview(&mut owner, &session, source);
                let chosen: Vec<_> = [
                    (7, "sample_login"),
                    (note, "secure_note"),
                    (6, "identity"),
                    (5, "card"),
                ]
                .into_iter()
                .enumerate()
                .filter_map(|(i, row)| (mask & (1 << i) != 0).then_some(row))
                .collect();
                args["ordinals"] = json!(chosen.iter().map(|(n, _)| n).collect::<Vec<_>>());
                let result = run(&mut owner, NOTE, args.clone()).unwrap();
                assert!(run(&mut owner, NOTE, args).is_none());
                let ids = result.as_array().unwrap();
                assert_eq!(ids.len(), chosen.len());
                let rows = owner.search(&session, "").unwrap();
                assert_eq!(rows.as_array().unwrap().len(), 6 + chosen.len());
                let mut seen = std::collections::BTreeSet::new();
                for (id, (_, kind)) in ids.iter().zip(&chosen) {
                    let id = id.as_str().unwrap();
                    let prefix = if *kind == "secure_note" {
                        "session-note-"
                    } else {
                        "session-record-"
                    };
                    let suffix = id.strip_prefix(prefix).unwrap();
                    assert!(seen.insert(id));
                    assert_eq!(suffix.len(), 32);
                    assert!(
                        suffix
                            .bytes()
                            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
                    );
                    owner.select(&session, id).unwrap();
                    assert_eq!(owner.reveal(&session, id).unwrap()["kind"], *kind);
                    assert!(
                        run(
                            &mut owner,
                            "demo_begin_edit",
                            json!({"session":session,"id":id})
                        )
                        .is_some()
                    );
                }
                let report = run(
                    &mut owner,
                    PREVIEW,
                    json!({"session":session,"source":source}),
                )
                .unwrap();
                for row in report["rows"].as_array().unwrap() {
                    assert_eq!(
                        row["imported"],
                        chosen.iter().any(|(n, _)| row["ordinal"] == *n)
                    );
                }
            }
        }
    }

    #[test]
    fn lost_batch_reply_is_reconciled_by_source_even_after_a_copy_is_removed() {
        for (source, other) in [("one_password", "bitwarden"), ("bitwarden", "one_password")] {
            let (mut owner, session) = opened();
            let mut batch = preview(&mut owner, &session, source);
            batch["ordinals"] = json!([5, 7]);
            // Publication succeeded but the caller never observed the returned IDs.
            drop(run(&mut owner, NOTE, batch.clone()).unwrap());
            assert!(run(&mut owner, NOTE, batch).is_none());
            let query = json!({"session":session,"source":source});
            let report = run(&mut owner, PREVIEW, query.clone()).unwrap();
            let consumed = |preview: &Value| {
                preview["rows"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|row| row["imported"] == true)
                    .map(|row| row["ordinal"].as_u64().unwrap())
                    .collect::<Vec<_>>()
            };
            assert_eq!(consumed(&report), [5, 7]);
            let rows = owner.search(&session, "Private Login").unwrap();
            assert_eq!(rows.as_array().unwrap().len(), 1);
            let id = rows[0]["id"].as_str().unwrap();
            owner.select(&session, id).unwrap();
            let draft = run(
                &mut owner,
                "demo_begin_edit",
                json!({"session":session,"id":id}),
            )
            .unwrap();
            let remove =
                json!({"session":session,"id":id,"revision":draft["revision"],"confirm":true});
            assert_eq!(
                run(&mut owner, "demo_delete_item", remove),
                Some(Value::Null)
            );
            let stale = json!({"session":session,"source":source,"preview":report["preview"],
                "ordinals":[6],"keepBoth":[]});
            assert!(run(&mut owner, NOTE, stale).is_none());
            let after = run(&mut owner, PREVIEW, query).unwrap();
            assert_eq!(consumed(&after), [5, 7]);
            assert_eq!(owner.search(&session, "Private Login").unwrap(), json!([]));
            let other_report = run(
                &mut owner,
                PREVIEW,
                json!({"session":session,"source":other}),
            )
            .unwrap();
            assert!(consumed(&other_report).is_empty());
            assert_eq!(other_report["rows"][4]["collision"], true);
            assert_eq!(other_report["rows"][6]["collision"], false);
        }
    }

    #[test]
    fn invalid_or_repeated_rows_and_provider_failures_never_publish_a_prefix() {
        let (mut owner, session) = opened();
        let before = owner.search(&session, "").unwrap();
        for bad in [
            json!([]),
            json!(5),
            json!([5, 5]),
            json!([5, 2]),
            json!([5, 8]),
            json!([5, "1"]),
            json!([1, 5, 6, 7, 1]),
        ] {
            let mut args = preview(&mut owner, &session, "one_password");
            args["ordinals"] = bad;
            assert!(run(&mut owner, NOTE, args.clone()).is_none());
            args["ordinals"] = json!([5]);
            assert!(run(&mut owner, NOTE, args).is_none());
        }
        for bad in [None, Some("wrong"), Some("invalid")] {
            let mut args = preview(&mut owner, &session, "one_password");
            args["ordinals"] = json!([1, 5]);
            owner.import_backend.as_mut().unwrap().item = match bad {
                None => |source, n| {
                    if n == 5 {
                        None
                    } else {
                        (mixed().item)(source, n)
                    }
                },
                Some("wrong") => |source, _| (mixed().item)(source, 1),
                _ => |source, n| {
                    let mut item = (mixed().item)(source, n)?;
                    if let ImportItem::Card { month, .. } = &mut item {
                        month.clear();
                    }
                    Some(item)
                },
            };
            assert!(run(&mut owner, NOTE, args).is_none());
            let active = owner.session.as_ref().unwrap();
            assert!(active.editable.is_empty() && active.imports.imported.is_empty());
            assert_eq!(owner.search(&session, "").unwrap(), before);
        }
        owner.import_backend = Some(mixed());
        let mut first = preview(&mut owner, &session, "one_password");
        first["ordinals"] = json!([5]);
        assert!(run(&mut owner, NOTE, first).is_some());
        let mut retry = preview(&mut owner, &session, "one_password");
        retry["ordinals"] = json!([6, 5]);
        assert!(run(&mut owner, NOTE, retry).is_none());
        assert_eq!(owner.session.as_ref().unwrap().imports.imported.len(), 1);
        assert_eq!(
            owner
                .search(&session, "")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            7
        );
    }

    #[test]
    fn overflow_preserves_revision_and_exact_fit_invalidates_it() {
        let (mut owner, session) = opened();
        for _ in 0..16 {
            owner.insert_note(&session, "Extra", "Body").unwrap();
        }
        let id = owner.insert_note(&session, "Original", "Body").unwrap();
        owner.search(&session, "Original").unwrap();
        owner.select(&session, id.as_str().unwrap()).unwrap();
        let edit = json!({"session":session,"id":id});
        let draft = run(&mut owner, "demo_begin_edit", edit.clone()).unwrap();
        let mut args = preview(&mut owner, &session, "bitwarden");
        args["ordinals"] = json!([2, 5, 7]);
        assert!(run(&mut owner, NOTE, args).is_none());
        let active = owner.session.as_ref().unwrap();
        assert_eq!(active.editable.len(), 17);
        assert!(active.imports.imported.is_empty());
        assert_eq!(
            owner.reveal(&session, id.as_str().unwrap()).unwrap()["note"],
            "Body"
        );
        let cancel = json!({"session":session,"id":id,"revision":draft["revision"]});
        assert_eq!(
            run(&mut owner, "demo_cancel_edit", cancel),
            Some(Value::Null)
        );
        let draft = run(&mut owner, "demo_begin_edit", edit).unwrap();
        let mut args = preview(&mut owner, &session, "bitwarden");
        args["ordinals"] = json!([2, 7]);
        assert_eq!(
            run(&mut owner, NOTE, args)
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert!(owner.reveal(&session, id.as_str().unwrap()).is_none());
        assert!(owner.session.as_ref().unwrap().edit.is_none());
        assert_eq!(
            owner
                .search(&session, "")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            25
        );
        owner.select(&session, id.as_str().unwrap()).unwrap();
        let remove = json!({"session":session,"id":id,"revision":draft["revision"],"confirm":true});
        assert!(run(&mut owner, "demo_delete_item", remove).is_none());
    }

    #[test]
    fn typed_selection_is_single_use_per_source_and_ordinal() {
        let (mut owner, session) = opened();
        for source in ["one_password", "bitwarden"] {
            let args = json!({"session":session,"source":source});
            let mut added = Vec::new();
            let note = if source == "bitwarden" { 2 } else { 1 };
            for ordinal in [7, 6, 5, note] {
                let report = run(&mut owner, PREVIEW, args.clone()).unwrap();
                assert_eq!(report.as_object().unwrap().len(), 2);
                assert_eq!(report["rows"].as_array().unwrap().len(), 7);
                for marker in ["Private Login", "demo-site", "alias.demo", "synthetic-only"] {
                    assert!(!report.to_string().contains(marker));
                }
                for row in report["rows"].as_array().unwrap() {
                    assert_eq!(row.as_object().unwrap().len(), 6);
                    assert_eq!(row["imported"], added.contains(&row["ordinal"]));
                }
                let keep = if source == "bitwarden" {
                    vec![ordinal]
                } else {
                    vec![]
                };
                let request = json!({"session":session,"source":source,"ordinals":[ordinal],"keepBoth":keep,"preview":report["preview"]});
                let id = run(&mut owner, NOTE, request.clone()).unwrap()[0].clone();
                let id = id.as_str().unwrap();
                assert!(!id.is_empty());
                let mut replay = request;
                replay["ordinals"] = json!([note]);
                assert!(run(&mut owner, NOTE, replay).is_none());
                added.push(json!(ordinal));
                owner.search(&session, "").unwrap();
                owner.select(&session, id).unwrap();
                let item = owner.reveal(&session, id).unwrap();
                match ordinal {
                    1 | 2 => assert_eq!(item["note"], "Private example"),
                    5 => assert!(
                        item["fields"]
                            .as_array()
                            .unwrap()
                            .contains(&json!({"label":"Number","value":"0000000000000035"}))
                    ),
                    6 => assert!(
                        item["fields"]
                            .as_array()
                            .unwrap()
                            .contains(&json!({"label":"Email","value":"sample@example.invalid"}))
                    ),
                    7 => {
                        assert!(id.starts_with("session-record-"));
                        assert_eq!(item["kind"], "sample_login");
                        assert_eq!(
                            item["fields"],
                            json!([
                                {"label":"Website","value":"https://demo-site.example.invalid"},
                                {"label":"Username","value":"alias.demo"},
                                {"label":"Password","value":"synthetic-only"},
                            ])
                        );
                    }
                    _ => unreachable!(),
                }
                if ordinal != note {
                    let mut duplicate = preview(&mut owner, &session, source);
                    duplicate["ordinals"] = json!([ordinal]);
                    assert!(run(&mut owner, NOTE, duplicate).is_none());
                }
            }
            let final_report = run(&mut owner, PREVIEW, args).unwrap();
            assert_eq!(final_report["preview"], "");
            assert_eq!(
                final_report["rows"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|row| row["imported"] == true)
                    .count(),
                4
            );
        }
        assert_eq!(
            owner
                .search(&session, "")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            14
        );
    }

    #[cfg(feature = "sample-otp-host")]
    #[test]
    fn imported_logins_cannot_reach_the_built_in_code_provider() {
        let (mut owner, session) = opened();
        owner.otp_backend = Some(|| panic!("imported Login reached the OTP provider"));
        for source in ["one_password", "bitwarden"] {
            let mut args = preview(&mut owner, &session, source);
            args["ordinals"] = json!([7]);
            if source == "bitwarden" {
                args["keepBoth"] = json!([7]);
            }
            let id = run(&mut owner, NOTE, args).unwrap()[0].clone();
            for query in ["demo-site", "alias.demo", "synthetic-only"] {
                assert_eq!(owner.search(&session, query).unwrap(), json!([]));
            }
            owner.search(&session, "Private Login").unwrap();
            owner.select(&session, id.as_str().unwrap()).unwrap();
            for target in [id, json!("synthetic-login")] {
                assert!(
                    run(
                        &mut owner,
                        "demo_totp",
                        json!({"session":session,"id":target})
                    )
                    .is_none()
                );
            }
        }
        owner.lock();
        let fresh = owner.unlock().unwrap();
        assert_eq!(
            owner
                .search(fresh["session"].as_str().unwrap(), "Private Login")
                .unwrap(),
            json!([])
        );
    }

    const STRUCTURED: [(&str, usize); 17] = [
        ("sample_document", 2),
        ("sample_api_credential", 3),
        ("sample_bank_account", 3),
        ("sample_crypto_wallet", 2),
        ("sample_database", 3),
        ("sample_driver_license", 3),
        ("sample_email_account", 3),
        ("sample_medical_record", 2),
        ("sample_membership", 3),
        ("sample_outdoor_license", 3),
        ("sample_passport", 3),
        ("sample_reward_program", 3),
        ("sample_ssh_key", 2),
        ("sample_server", 3),
        ("sample_social_security_number", 3),
        ("sample_software_license", 3),
        ("sample_wireless_router", 3),
    ];

    #[test]
    fn temporary_editor_types_do_not_authorize_any_import_row() {
        for (sample, _) in STRUCTURED.into_iter().chain([
            ("sample_password", 1),
            ("sample_unknown", 0),
            ("sample_custom", 0),
        ]) {
            for kind in [sample.strip_prefix("sample_").unwrap(), sample] {
                for source in [ImportSource::OnePassword, ImportSource::Bitwarden] {
                    for ordinal in 1..=8 {
                        for mapping in [kind, "login", "secure_note", "card", "identity"] {
                            let row = ImportRow {
                                collision: false,
                                ordinal,
                                kind,
                                mapping,
                                omissions: vec![],
                            };
                            assert!(row.eligible(source).is_none());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn structured_creation_invalidates_pending_previews() {
        let (mut owner, session) = opened();
        for (kind, count) in STRUCTURED {
            let confirm = preview(&mut owner, &session, "bitwarden");
            let record = json!({"kind":kind,"values":vec!["Example";count]});
            let create = json!({"session":session,"title":"Sample item","record":record});
            assert!(
                run(&mut owner, "demo_create_record", create).is_some(),
                "{kind}"
            );
            assert!(run(&mut owner, NOTE, confirm).is_none());
        }
    }

    #[test]
    fn reviewed_login_exposes_only_codes_and_blocks_the_entire_selection() {
        for (source, blocked, reasons) in [
            (
                "one_password",
                2usize,
                json!(["credentials", "history", "hotp", "passkey"]),
            ),
            ("bitwarden", 1, json!(["credentials", "totp", "passkey"])),
        ] {
            let (mut owner, session) = opened();
            let before = owner.search(&session, "").unwrap();
            let report = run(
                &mut owner,
                PREVIEW,
                json!({"session":session,"source":source}),
            )
            .unwrap();
            let rows = report["rows"].as_array().unwrap();
            assert_eq!(rows.len(), 7);
            assert_eq!(
                rows.iter()
                    .filter(|row| row["omissions"] == json!([]))
                    .count(),
                4
            );
            assert!(
                rows[blocked - 1]
                    == json!({
                        "kind":"login","mapping":"review","ordinal":blocked,"omissions":reasons,
                        "collision":false,"imported":false
                    })
            );
            owner.import_backend.as_mut().unwrap().item =
                |_, _| panic!("blocked batch reached provider");
            let request = json!({"session":session,"source":source,"preview":report["preview"],
                "ordinals":[7,blocked],"keepBoth":[]});
            assert!(run(&mut owner, NOTE, request).is_none());
            assert!(owner.search(&session, "").unwrap() == before);
        }
    }

    #[test]
    fn login_requires_the_exact_clean_row_and_native_record_shape() {
        let (mut owner, session) = opened();
        for source in [ImportSource::OnePassword, ImportSource::Bitwarden] {
            for (ordinal, mapping, omissions) in [
                (1, "login", vec![]),
                (2, "login", vec![]),
                (7, "review", vec![]),
                (7, "login", vec!["credentials"]),
                (7, "login", vec!["hotp"]),
                (7, "login", vec!["totp"]),
                (7, "login", vec!["passkey"]),
            ] {
                let row = ImportRow {
                    collision: false,
                    ordinal,
                    kind: "login",
                    mapping,
                    omissions,
                };
                assert!(row.eligible(source).is_none());
            }
        }
        let mut request = preview(&mut owner, &session, "one_password");
        request["ordinals"] = json!([7]);
        owner.import_backend.as_mut().unwrap().item = |_, _| {
            Some(ImportItem::Login {
                title: "Invalid".into(),
                website: "https://outside.example.invalid".into(),
                username: "alias.demo".into(),
                password: "synthetic-only".into(),
            })
        };
        assert!(run(&mut owner, NOTE, request.clone()).is_none());
        owner.import_backend = Some(mixed());
        assert!(run(&mut owner, NOTE, request).is_none());
        assert_eq!(owner.search(&session, "Invalid").unwrap(), json!([]));
        let mut retry = preview(&mut owner, &session, "one_password");
        retry["ordinals"] = json!([7]);
        assert!(run(&mut owner, NOTE, retry).is_some());
    }

    #[test]
    fn blocked_and_invalid_confirmations_never_publish() {
        let (mut owner, session) = opened();
        owner.import_backend = Some(mixed());
        for ordinal in [0, 2, 3, 4, 8, usize::MAX] {
            let mut request = preview(&mut owner, &session, "one_password");
            request["ordinals"] = json!([ordinal]);
            assert!(run(&mut owner, NOTE, request.clone()).is_none());
            request["ordinals"] = json!([1]);
            assert!(run(&mut owner, NOTE, request).is_none());
        }
        for ordinal in [json!(true), json!("1"), Value::Null, json!(-1), json!(1.5)] {
            let mut request = preview(&mut owner, &session, "bitwarden");
            request["ordinals"] = json!([ordinal]);
            assert!(run(&mut owner, NOTE, request).is_none());
        }
        let mut request = preview(&mut owner, &session, "bitwarden");
        request["ordinals"] = json!([5]);
        owner.import_backend.as_mut().unwrap().item = |_, _| {
            Some(ImportItem::SecureNote {
                title: "Wrong".into(),
                notes: "Type".into(),
            })
        };
        assert!(run(&mut owner, NOTE, request.clone()).is_none());
        owner.import_backend = Some(mixed());
        assert!(run(&mut owner, NOTE, request).is_none());
        let mut retry = preview(&mut owner, &session, "bitwarden");
        retry["ordinals"] = json!([5]);
        assert!(run(&mut owner, NOTE, retry).is_some());
        assert_eq!(
            owner
                .search(&session, "")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            7
        );
    }

    #[test]
    fn guide_requires_current_session_and_preserves_preview() {
        let (mut owner, session) = opened();
        owner.import_backend.as_mut().unwrap().guide = || ImportGuide {
            categories: vec![GuideCategory {
                label: "Custom category",
                display: "Example",
                creation: "Unavailable",
                preservation: "Keep the source",
                backend: "Manual review",
                action: "Check the fields",
                examples: vec![GuideExample {
                    label: "Template",
                    value: "Fictional loan",
                }],
            }],
            checks: vec![],
        };
        let before = owner.search(&session, "").unwrap();
        let mut confirm = preview(&mut owner, &session, "bitwarden");
        confirm["ordinals"] = json!([2, 5, 7]);
        let command = "demo_import_guide";
        let request = json!({"session":session});
        assert!(run(&mut owner, command, json!({"session":"stale"})).is_none());
        assert!(run(&mut owner, command, json!({"session":session,"path":"x"})).is_none());
        for key in ["examples", "category", "value", "ordinal", "source"] {
            let mut injected = request.clone();
            injected[key] = json!("forbidden");
            assert!(run(&mut owner, command, injected).is_none());
        }
        assert!(
            Command::parse(command)
                .unwrap()
                .run(&mut owner, &InvokeBody::Json(request.clone()), false)
                .is_none()
        );
        let guide = run(&mut owner, command, request.clone()).unwrap();
        assert_eq!(
            guide["categories"][0]["examples"],
            json!([{"label":"Template","value":"Fictional loan"}])
        );
        assert_eq!(owner.search(&session, "").unwrap(), before);
        assert_eq!(owner.search(&session, "Fictional loan").unwrap(), json!([]));
        assert!(run(&mut owner, NOTE, confirm).is_some());
        owner.lock();
        assert!(run(&mut owner, command, request).is_none());
    }

    #[test]
    fn only_current_preview_can_add_and_each_row_is_consumed_once() {
        let (mut owner, session) = opened();
        let first = preview(&mut owner, &session, "one_password");
        let second = preview(&mut owner, &session, "bitwarden");
        assert!(run(&mut owner, NOTE, first).is_none());
        for (key, value) in [
            ("session", "stale"),
            ("source", "one_password"),
            ("preview", "wrong"),
            ("title", "override"),
        ] {
            let mut bad = second.clone();
            bad[key] = json!(value);
            assert!(run(&mut owner, NOTE, bad).is_none());
        }
        let id = run(&mut owner, NOTE, second.clone()).unwrap()[0].clone();
        let id = id.as_str().unwrap();
        assert!(id.starts_with("session-note-"));
        assert!(run(&mut owner, NOTE, second).is_none());
        let again = run(
            &mut owner,
            PREVIEW,
            json!({"session":session,"source":"bitwarden"}),
        )
        .unwrap();
        assert_eq!(again["rows"][1]["imported"], true);
        assert_eq!(again["preview"].as_str().unwrap().len(), 32);
        assert!(
            run(
                &mut owner,
                NOTE,
                json!({"session":session,"source":"bitwarden","preview":"","ordinals":[1],"keepBoth":[]})
            )
            .is_none()
        );
        let rows = owner.search(&session, "Sample note").unwrap();
        assert_eq!(rows.as_array().unwrap().len(), 1);
        assert!(!rows.to_string().contains("Private example"));
        assert!(owner.reveal(&session, id).is_none());
        owner.select(&session, id).unwrap();
        assert_eq!(
            owner.reveal(&session, id).unwrap()["note"],
            "Private example"
        );
        let mut other = preview(&mut owner, &session, "one_password");
        other["keepBoth"] = json!([1]);
        assert!(run(&mut owner, NOTE, other).is_some());
        assert!(owner.reveal(&session, id).is_none());
        assert_eq!(
            owner
                .search(&session, "")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            8
        );
        owner.lock();
        let next = owner.unlock().unwrap()["session"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(
            owner.search(&next, "").unwrap().as_array().unwrap().len(),
            6
        );
        let fresh = preview(&mut owner, &next, "one_password");
        assert!(run(&mut owner, NOTE, fresh).is_some());
    }

    #[test]
    fn copying_an_imported_note_invalidates_the_preview_and_keeps_the_row_consumed() {
        let (mut owner, session) = opened();
        let first = preview(&mut owner, &session, "bitwarden");
        let id = run(&mut owner, NOTE, first).unwrap()[0].clone();
        owner.search(&session, "").unwrap();
        owner.select(&session, id.as_str().unwrap()).unwrap();
        let pending = preview(&mut owner, &session, "one_password");
        let draft = run(
            &mut owner,
            "demo_begin_edit",
            json!({"session":session,"id":id}),
        )
        .unwrap();
        let copy = run(&mut owner, "demo_copy_note", json!({
            "session":session,"id":id,"revision":draft["revision"],"title":"Separate note","note":"Copy"
        })).unwrap();
        assert_ne!(copy, id);
        assert!(run(&mut owner, NOTE, pending).is_none());
        let report = run(
            &mut owner,
            PREVIEW,
            json!({"session":session,"source":"bitwarden"}),
        )
        .unwrap();
        assert_eq!(report["rows"][1]["imported"], true);
    }

    #[test]
    fn editing_and_removing_a_copy_revoke_previews_and_keep_the_row_consumed() {
        let (mut owner, session) = opened();
        let first = preview(&mut owner, &session, "bitwarden");
        let id = run(&mut owner, NOTE, first).unwrap()[0].clone();
        for deleting in [false, true] {
            owner.search(&session, "").unwrap();
            owner.select(&session, id.as_str().unwrap()).unwrap();
            let pending = preview(&mut owner, &session, "one_password");
            let draft = run(
                &mut owner,
                "demo_begin_edit",
                json!({"session":session,"id":id}),
            )
            .unwrap();
            let mut request = json!({"session":session,"id":id,"revision":draft["revision"]});
            if deleting {
                assert_eq!(draft["note"], "Updated");
                request["confirm"] = json!(true);
                assert_eq!(
                    run(&mut owner, "demo_delete_item", request),
                    Some(Value::Null)
                );
            } else {
                request["title"] = json!("Copy");
                request["note"] = json!("Updated");
                assert_eq!(
                    run(&mut owner, "demo_update_item", request),
                    Some(id.clone())
                );
            }
            assert!(run(&mut owner, NOTE, pending).is_none());
            let report = run(
                &mut owner,
                PREVIEW,
                json!({"session":session,"source":"bitwarden"}),
            )
            .unwrap();
            assert_eq!(report["rows"][1]["imported"], true);
        }
        assert_eq!(owner.search(&session, "Copy").unwrap(), json!([]));
    }

    #[test]
    fn successful_record_creation_invalidates_an_outstanding_preview() {
        let (mut owner, session) = opened();
        for record in [
            json!({"kind":"sample_password","password":"synthetic-only"}),
            json!({"kind":"card","holder":"Example","digits":"1234","month":"12","year":"2030"}),
            json!({"kind":"identity","first":"Test","last":"Example","alias":"test"}),
        ] {
            let confirm = preview(&mut owner, &session, "bitwarden");
            let create = json!({"session":session,"title":"Sample item","record":record});
            assert!(run(&mut owner, "demo_create_record", create).is_some());
            assert!(run(&mut owner, NOTE, confirm).is_none());
        }
        let fresh = preview(&mut owner, &session, "bitwarden");
        assert!(run(&mut owner, NOTE, fresh).is_some());
    }

    #[test]
    fn no_ambient_access_or_reuse_after_lock_or_collection_change() {
        let (mut owner, session) = opened();
        let request = json!({"session":session,"source":"bitwarden"});
        assert!(run(&mut owner, NOTE, request.clone()).is_none());
        for bad in [
            json!({"session":session,"source":"unknown"}),
            json!({"session":session,"source":"bitwarden","path":"other"}),
            json!([session, "bitwarden"]),
        ] {
            assert!(run(&mut owner, PREVIEW, bad).is_none());
        }
        let body = InvokeBody::Json(request.clone());
        assert!(
            Command::parse(PREVIEW)
                .unwrap()
                .run(&mut owner, &body, false)
                .is_none()
        );
        owner.document_ready = false;
        assert!(run(&mut owner, PREVIEW, request.clone()).is_none());
        owner.document_ready = true;
        let confirm = preview(&mut owner, &session, "bitwarden");
        assert!(
            Command::parse(NOTE)
                .unwrap()
                .run(&mut owner, &InvokeBody::Json(confirm.clone()), false)
                .is_none()
        );
        owner.insert_note(&session, "Example", "Synthetic").unwrap();
        assert!(run(&mut owner, NOTE, confirm).is_none());
        let mut pending = preview(&mut owner, &session, "bitwarden");
        pending["ordinals"] = json!([2, 5, 6, 7]);
        owner.lock();
        assert!(run(&mut owner, NOTE, pending.clone()).is_none());
        owner.unlock().unwrap();
        assert!(run(&mut owner, NOTE, pending).is_none());
        let new_session = owner.session.as_ref().unwrap().token.clone();
        let preview = preview(&mut owner, &new_session, "bitwarden");
        owner.import_backend = None;
        assert!(run(&mut owner, NOTE, preview.clone()).is_none());
        assert!(
            run(
                &mut owner,
                PREVIEW,
                json!({"session":preview["session"],"source":"bitwarden"})
            )
            .is_none()
        );
    }
}
