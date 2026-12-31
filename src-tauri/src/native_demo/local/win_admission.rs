//! Test-only serialized admission for a single Windows observer registration.
use deephatch_core::vault_service::VaultLifecycleEvent;

type Event = VaultLifecycleEvent<'static>;

pub(super) trait Source {
    /// False means delivery is no longer reliable, even if some events arrived.
    fn drain(&self, apply: impl FnMut(Event)) -> bool;
}

pub(super) struct Guard<'a, S, O> {
    source: Option<&'a S>,
    owner: O,
    apply: fn(&mut O, Event),
}

impl<'a, S: Source, O> Guard<'a, S, O> {
    pub(super) fn new(source: Option<&'a S>, mut owner: O, apply: fn(&mut O, Event)) -> Self {
        if source.is_none() {
            apply(&mut owner, Event::SessionLock);
        }
        Self {
            source,
            owner,
            apply,
        }
    }

    pub(super) fn pump(&mut self) -> Option<usize> {
        // Only a completed, healthy drain can restore the reference. Loss
        // permanently closes this guard, including after a later OS unlock.
        let source = self.source.take()?;
        let mut count = 0;
        if !source.drain(|event| {
            (self.apply)(&mut self.owner, event);
            count += 1;
        }) {
            (self.apply)(&mut self.owner, Event::SessionLock);
            return None;
        }
        self.source = Some(source);
        Some(count)
    }

    /// Never run queued work on a drain that revoked the previous generation.
    pub(super) fn admit<T>(&mut self, work: impl FnOnce(&mut O) -> T) -> Option<T> {
        (self.pump()? == 0).then(|| work(&mut self.owner))
    }
}
