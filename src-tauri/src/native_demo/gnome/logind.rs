//! Private system bus observer. Never consult the desktop session bus, a
//! caller-supplied session ID or a replacement owner of the logind name.
use std::{
    collections::HashMap,
    sync::atomic::{AtomicU8, Ordering},
};

use deephatch_core::vault_service::VaultLifecycleEvent;
use gio::{
    DBusCallFlags, DBusConnection, DBusConnectionFlags, DBusSignalFlags, SignalSubscription,
    glib::{
        Variant,
        variant::{FromVariant, ObjectPath, StaticVariantType, ToVariant},
    },
};

const BUS: &str = "org.freedesktop.DBus";
const BUS_PATH: &str = "/org/freedesktop/DBus";
const NAME: &str = "org.freedesktop.login1";
const ROOT: &str = "/org/freedesktop/login1";
const MANAGER: &str = "org.freedesktop.login1.Manager";
const SESSION: &str = "org.freedesktop.login1.Session";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Locked(bool),
    Sleep(bool),
    Lost,
}

// Independent reasons to deny access. Only a fresh launch can repair a
// broken observer. Unlocking the desktop never reopens a vault.
pub struct Gate(AtomicU8);

const STARTING: u8 = 8;

impl Default for Gate {
    fn default() -> Self {
        Self(AtomicU8::new(STARTING))
    }
}

impl Gate {
    pub fn started(&self) {
        self.0.fetch_and(!STARTING, Ordering::Release);
    }

    pub fn blocked(&self) -> bool {
        self.0.load(Ordering::Acquire) != 0
    }

    pub fn observe(&self, event: Event) -> Option<VaultLifecycleEvent<'static>> {
        const LOCKED: u8 = 1;
        const SLEEPING: u8 = 2;
        const LOST: u8 = 4;
        let (bit, set, signal) = match event {
            Event::Locked(true) => (LOCKED, true, Some(VaultLifecycleEvent::SessionLock)),
            Event::Locked(false) => (LOCKED, false, None),
            Event::Sleep(true) => (SLEEPING, true, Some(VaultLifecycleEvent::Suspend)),
            Event::Sleep(false) => (SLEEPING, false, Some(VaultLifecycleEvent::Resume)),
            Event::Lost => (LOST, true, Some(VaultLifecycleEvent::SessionLock)),
        };
        if set {
            self.0.fetch_or(bit, Ordering::Release);
        } else {
            self.0.fetch_and(!bit, Ordering::Release);
        }
        signal
    }
}

// FromVariant alone can accept extra tuple members and attempt to unpack
// unrelated containers. Validate the entire wire signature before traversal.
fn exact<T: FromVariant + StaticVariantType>(body: &Variant) -> Option<T> {
    if body.type_() != T::static_variant_type().as_ref() {
        return None;
    }
    body.get::<T>()
}

fn owner_changed(body: &Variant) -> Option<Event> {
    match exact::<(String, String, String)>(body) {
        Some((name, _, _)) if name != NAME => None,
        _ => Some(Event::Lost),
    }
}

fn changed(body: &Variant) -> Option<Event> {
    let Some((interface, values, invalid)) =
        exact::<(String, HashMap<String, Variant>, Vec<String>)>(body)
    else {
        return Some(Event::Lost);
    };
    if interface != SESSION {
        return None;
    }
    if invalid.iter().any(|key| key == "LockedHint") {
        return Some(Event::Lost);
    }
    values
        .get("LockedHint")
        .map(|value| exact::<bool>(value).map_or(Event::Lost, Event::Locked))
}

fn sleep(body: &Variant) -> Event {
    exact::<(bool,)>(body).map_or(Event::Lost, |(value,)| Event::Sleep(value))
}

fn removed(body: &Variant, session: &str) -> Option<Event> {
    match exact::<(String, ObjectPath)>(body) {
        Some((_, path)) if path.as_str() != session => None,
        _ => Some(Event::Lost),
    }
}

fn call<T: FromVariant + StaticVariantType>(
    bus: &DBusConnection,
    owner: &str,
    path: &str,
    interface: &str,
    method: &str,
    args: Variant,
) -> Option<T> {
    let reply = bus
        .call_sync(
            Some(owner),
            path,
            interface,
            method,
            Some(&args),
            Some(T::static_variant_type().as_ref()),
            DBusCallFlags::NO_AUTO_START,
            2000,
            None::<&gio::Cancellable>,
        )
        .ok()?;
    exact(&reply)
}

fn owner(bus: &DBusConnection) -> Option<String> {
    let (unique,): (String,) = call(
        bus,
        BUS,
        BUS_PATH,
        BUS,
        "GetNameOwner",
        (NAME,).to_variant(),
    )?;
    gio::dbus_is_unique_name(&unique).then_some(unique)
}

fn current(bus: &DBusConnection, unique: &str) -> Option<ObjectPath> {
    // PID zero asks logind for the bus caller's session, including across PID namespaces.
    let (path,): (ObjectPath,) = call(
        bus,
        unique,
        ROOT,
        MANAGER,
        "GetSessionByPID",
        (0u32,).to_variant(),
    )?;
    path.starts_with("/org/freedesktop/login1/session/")
        .then_some(path)
}

fn property(
    bus: &DBusConnection,
    unique: &str,
    path: &str,
    interface: &str,
    key: &str,
) -> Option<bool> {
    let (value,): (Variant,) = call(
        bus,
        unique,
        path,
        PROPERTIES,
        "Get",
        (interface, key).to_variant(),
    )?;
    exact(&value)
}

// GIO's convenience subscription does not report AddMatch failures. Ask
// the bus explicitly and require acknowledgement before taking snapshots.
fn watch(
    bus: &DBusConnection,
    sender: &str,
    path: &str,
    interface: &str,
    member: &str,
    arg: Option<&str>,
    handler: impl Fn(&Variant) + 'static,
) -> Option<SignalSubscription> {
    let sub = bus.subscribe_to_signal(
        Some(sender),
        Some(interface),
        Some(member),
        Some(path),
        arg,
        DBusSignalFlags::NO_MATCH_RULE,
        move |signal| handler(signal.parameters),
    );
    let mut rule = format!(
        "type='signal',sender='{sender}',path='{path}',interface='{interface}',member='{member}'"
    );
    if let Some(arg) = arg {
        rule.push_str(&format!(",arg0='{arg}'"));
    }
    call::<()>(bus, BUS, BUS_PATH, BUS, "AddMatch", (rule,).to_variant())?;
    Some(sub)
}

fn confirmed(
    unique: &str,
    session: &ObjectPath,
    locked: Option<bool>,
    sleeping: Option<bool>,
    current_session: Option<ObjectPath>,
    current_owner: Option<String>,
    closed: bool,
) -> bool {
    locked == Some(false)
        && sleeping == Some(false)
        && current_session.as_ref() == Some(session)
        && current_owner.as_deref() == Some(unique)
        && !closed
}

pub fn subscribe(
    notify: impl Fn(Event) + Clone + Send + Sync + 'static,
) -> Option<Vec<SignalSubscription>> {
    let bus = DBusConnection::for_address_sync(
        "unix:path=/run/dbus/system_bus_socket",
        DBusConnectionFlags::AUTHENTICATION_CLIENT | DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
        None,
        None::<&gio::Cancellable>,
    )
    .ok()?;
    let closed = notify.clone();
    bus.connect_closed(move |_, _, _| closed(Event::Lost));
    let lost = notify.clone();
    let name = watch(
        &bus,
        BUS,
        BUS_PATH,
        BUS,
        "NameOwnerChanged",
        Some(NAME),
        move |body| {
            if let Some(event) = owner_changed(body) {
                lost(event);
            }
        },
    )?;
    let unique = owner(&bus)?;
    let session = current(&bus, &unique)?;
    let path = session.clone();
    let gone = notify.clone();
    let removal = watch(
        &bus,
        &unique,
        ROOT,
        MANAGER,
        "SessionRemoved",
        None,
        move |body| {
            if let Some(event) = removed(body, path.as_str()) {
                gone(event);
            }
        },
    )?;
    let power = notify.clone();
    let suspend = watch(
        &bus,
        &unique,
        ROOT,
        MANAGER,
        "PrepareForSleep",
        None,
        move |body| power(sleep(body)),
    )?;
    let lock = watch(
        &bus,
        &unique,
        &session,
        PROPERTIES,
        "PropertiesChanged",
        Some(SESSION),
        move |body| {
            if let Some(event) = changed(body) {
                notify(event);
            }
        },
    )?;
    // Revalidate both identities after installing the exact-path rules.
    confirmed(
        &unique,
        &session,
        property(&bus, &unique, &session, SESSION, "LockedHint"),
        property(&bus, &unique, ROOT, MANAGER, "PreparingForSleep"),
        current(&bus, &unique),
        owner(&bus),
        bus.is_closed(),
    )
    .then_some(vec![name, removal, suspend, lock])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binding_requires_stable_identities_and_unlocked_snapshots() {
        let path = ObjectPath::try_from("/org/freedesktop/login1/session/_31").unwrap();
        let ready = |locked, sleeping, session, owner: Option<&str>, closed| {
            confirmed(
                ":1.2",
                &path,
                locked,
                sleeping,
                session,
                owner.map(str::to_owned),
                closed,
            )
        };
        let ok = Some(false);
        let session = Some(path.clone());
        let owner = Some(":1.2");
        assert!(ready(ok, ok, session.clone(), owner, false));
        for bad in [None, Some(true)] {
            assert!(!ready(bad, ok, session.clone(), owner, false));
            assert!(!ready(ok, bad, session.clone(), owner, false));
        }
        assert!(!ready(ok, ok, None, owner, false));
        assert!(!ready(
            ok,
            ok,
            Some(ObjectPath::try_from("/other").unwrap()),
            owner,
            false
        ));
        assert!(!ready(ok, ok, session.clone(), None, false));
        assert!(!ready(ok, ok, session.clone(), Some(":1.3"), false));
        assert!(!ready(ok, ok, session, owner, true));
    }

    #[test]
    fn only_current_session_lock_hint_changes_count() {
        let update = |interface: &str, key: &str, value: Variant, invalid: Vec<&str>| {
            changed(&(interface, HashMap::from([(key, value)]), invalid).to_variant())
        };
        for value in [true, false] {
            assert_eq!(
                update(SESSION, "LockedHint", value.to_variant(), vec![]),
                Some(Event::Locked(value))
            );
        }
        assert_eq!(update(SESSION, "IdleHint", true.to_variant(), vec![]), None);
        assert_eq!(
            update(MANAGER, "LockedHint", true.to_variant(), vec![]),
            None
        );
        assert_eq!(
            update(SESSION, "LockedHint", 0u32.to_variant(), vec![]),
            Some(Event::Lost)
        );
        assert_eq!(
            update(SESSION, "IdleHint", true.to_variant(), vec!["LockedHint"]),
            Some(Event::Lost)
        );
        assert_eq!(changed(&().to_variant()), Some(Event::Lost));
        let removed_path = ("c1", ObjectPath::try_from("/session/c1").unwrap()).to_variant();
        assert_eq!(removed(&removed_path, "/session/c2"), None);
        assert_eq!(removed(&removed_path, "/session/c1"), Some(Event::Lost));
        assert_eq!(removed(&().to_variant(), "/session/c1"), Some(Event::Lost));
    }

    #[test]
    fn malformed_signal_bodies_permanently_revoke_instead_of_unlocking() {
        let path = ObjectPath::try_from("/session/c2").unwrap();
        let values = HashMap::from([("LockedHint", false.to_variant())]);
        let invalid = Vec::<String>::new();
        let extra = (SESSION, values, &invalid, false).to_variant();
        let wrong_dictionary = (SESSION, vec![1u32], &invalid).to_variant();
        let wrong_value = (
            SESSION,
            HashMap::from([("LockedHint", (false,).to_variant())]),
            &invalid,
        )
            .to_variant();
        for event in [
            owner_changed(&(NAME, ":1.2", ":1.3", false).to_variant()).unwrap(),
            sleep(&(false, true).to_variant()),
            removed(&("c2", path, 1u32).to_variant(), "/session/c1").unwrap(),
            changed(&extra).unwrap(),
            changed(&wrong_dictionary).unwrap(),
            changed(&wrong_value).unwrap(),
        ] {
            assert_eq!(event, Event::Lost);
            let gate = Gate::default();
            gate.started();
            assert!(matches!(
                gate.observe(event),
                Some(VaultLifecycleEvent::SessionLock)
            ));
            gate.observe(Event::Locked(false));
            gate.observe(Event::Sleep(false));
            assert!(gate.blocked());
        }
    }

    #[test]
    fn admission_replies_require_exact_tuple_signatures() {
        let path = ObjectPath::try_from("/session/c2").unwrap();
        assert!(exact::<()>(&().to_variant()).is_some());
        assert!(exact::<()>(&(true,).to_variant()).is_none());
        assert!(exact::<(String,)>(&(":1.2", false).to_variant()).is_none());
        assert!(exact::<(String,)>(&(&path,).to_variant()).is_none());
        assert!(exact::<(ObjectPath,)>(&("/session/c2",).to_variant()).is_none());
        assert!(exact::<(ObjectPath,)>(&(path, false).to_variant()).is_none());
        assert!(exact::<(Variant,)>(&(false,).to_variant()).is_none());
        assert!(exact::<(Variant,)>(&(false.to_variant(), false).to_variant()).is_none());
        let (wrong,) = exact::<(Variant,)>(&((false,).to_variant(),).to_variant()).unwrap();
        assert!(exact::<bool>(&wrong).is_none());
        assert_eq!(
            owner_changed(&(NAME, ":1.2", "").to_variant()),
            Some(Event::Lost)
        );
        assert_eq!(owner_changed(&("unrelated", ":1.2", "").to_variant()), None);
    }

    #[test]
    fn independent_sleep_and_lock_hints_cannot_restore_access_after_loss() {
        let gate = Gate::default();
        assert!(gate.blocked());
        assert!(matches!(
            gate.observe(Event::Locked(true)),
            Some(VaultLifecycleEvent::SessionLock)
        ));
        gate.started();
        assert!(gate.blocked());
        assert!(matches!(
            gate.observe(sleep(&(true,).to_variant())),
            Some(VaultLifecycleEvent::Suspend)
        ));
        assert!(gate.observe(Event::Locked(false)).is_none());
        assert!(gate.blocked());
        for _ in 0..2 {
            assert!(matches!(
                gate.observe(sleep(&(false,).to_variant())),
                Some(VaultLifecycleEvent::Resume)
            ));
            assert!(!gate.blocked());
        }
        assert_eq!(sleep(&(0u32,).to_variant()), Event::Lost);
        assert!(matches!(
            gate.observe(Event::Lost),
            Some(VaultLifecycleEvent::SessionLock)
        ));
        gate.started();
        gate.observe(Event::Locked(false));
        gate.observe(Event::Sleep(false));
        assert!(gate.blocked());
    }
}
