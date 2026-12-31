//! Win32 boundary for the opt-in fictional sample and proof. No window or pointer leaves this module.
use std::{
    cell::Cell,
    ptr::{null, null_mut},
    rc::Rc,
    sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND},
    System::{LibraryLoader::GetModuleHandleW, RemoteDesktop::*},
    UI::WindowsAndMessaging::*,
};
use windows_sys::core::w;

use super::{Event, messages::classify};

const CLASS: *const u16 = w!("DeepHatchSyntheticSessionProof");

struct Route {
    hwnd: HWND,
    session: u32,
    sender: SyncSender<Event>,
    ready: Arc<AtomicBool>,
    locked: Rc<Cell<bool>>,
}

thread_local! {
    static ROUTE: Cell<Option<Route>> = const { Cell::new(None) };
}

// Never borrow owner state or wait in a system callback. Losing the sender
// (including on overflow) permanently disconnects this registration.
fn forward(hwnd: HWND, message: u32, reason: usize, data: isize) {
    ROUTE.with(|slot| {
        let Some(route) = slot.take() else { return };
        if route.hwnd == hwnd {
            if matches!(message, WM_CLOSE | WM_NCDESTROY)
                || (message == WM_WTSSESSION_CHANGE
                    && u32::try_from(data as usize) == Ok(route.session)
                    && matches!(
                        u32::try_from(reason),
                        Ok(WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT | WTS_SESSION_LOGOFF)
                    ))
            {
                route.ready.store(false, Ordering::Release);
                return;
            }
            if message == WM_WTSSESSION_CHANGE && u32::try_from(data as usize) == Ok(route.session)
            {
                if reason == WTS_SESSION_LOCK as usize {
                    route.locked.set(true);
                }
                if reason == WTS_SESSION_UNLOCK as usize {
                    route.locked.set(false);
                }
            }
            if let Some(event) = classify(route.session, message, reason, data) {
                route.ready.store(false, Ordering::Release);
                if route.sender.try_send(event).is_err() {
                    return;
                }
            }
        }
        slot.set(Some(route));
    });
}

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, reason: usize, data: isize) -> isize {
    if matches!(
        message,
        WM_WTSSESSION_CHANGE | WM_POWERBROADCAST | WM_CLOSE | WM_NCDESTROY
    ) {
        // No unwind through the OS. A panic after taking the route disconnects it.
        let _ = std::panic::catch_unwind(|| forward(hwnd, message, reason, data));
        match message {
            WM_POWERBROADCAST => return 1,
            WM_WTSSESSION_CHANGE | WM_CLOSE => return 0,
            _ => {}
        }
    }
    // SAFETY: pass the unchanged arguments of this OS callback to its default handler.
    unsafe { DefWindowProcW(hwnd, message, reason, data) }
}

#[cfg(test)]
pub(super) enum Stimulus {
    Lock,
    ForeignLock,
    Disconnect,
    Unlock,
    Suspend,
    Automatic,
    Resume,
    Status,
    Close,
}

// Raw handles make the guard thread-affine. There is only one class per
// process and registration failure never reuses another window's class.
pub(super) struct Listener {
    module: HINSTANCE,
    hwnd: HWND,
    session: u32,
    registered: bool,
    locked: Rc<Cell<bool>>,
    receiver: Receiver<Event>,
}

impl Listener {
    #[cfg(test)]
    pub(super) fn open() -> Self {
        Self::register(Arc::new(AtomicBool::new(false)))
    }

    pub(super) fn register(ready: Arc<AtomicBool>) -> Self {
        let mut session = 0;
        // SAFETY: valid process ID and writable DWORD. Null means current module.
        let module = unsafe {
            assert_ne!(ProcessIdToSessionId(std::process::id(), &mut session), 0);
            GetModuleHandleW(null())
        };
        assert!(!module.is_null());
        let class = WNDCLASSW {
            hInstance: module,
            lpszClassName: CLASS,
            lpfnWndProc: Some(procedure),
            ..Default::default()
        };
        let (sender, receiver) = sync_channel(8);
        // SAFETY: class name is static UTF-16. Callback and module live through teardown.
        assert_ne!(unsafe { RegisterClassW(&class) }, 0);
        let mut listener = Self {
            module,
            hwnd: null_mut(),
            session,
            registered: false,
            locked: Rc::new(Cell::new(false)),
            receiver,
        };
        // SAFETY: our registered class, no children, menu, payload or visible style.
        // A hidden top-level window can receive system broadcasts.
        listener.hwnd = unsafe {
            CreateWindowExW(
                0,
                CLASS,
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                module,
                null(),
            )
        };
        let hwnd = listener.hwnd;
        assert!(!hwnd.is_null());
        ROUTE.with(|slot| {
            slot.set(Some(Route {
                hwnd,
                session,
                sender,
                ready,
                locked: listener.locked.clone(),
            }))
        });
        // SAFETY: the guard owns this live window on this thread.
        unsafe {
            assert_eq!(IsWindowVisible(hwnd), 0);
            assert_ne!(
                WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION),
                0,
                "WTS registration failed: {}",
                std::io::Error::last_os_error()
            );
        }
        listener.registered = true;
        listener
    }

    #[cfg(test)]
    pub(super) fn send(&self, stimulus: Stimulus) {
        use Stimulus::*;
        let (message, reason, data) = match stimulus {
            Lock => (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK, self.session),
            Disconnect => (WM_WTSSESSION_CHANGE, WTS_REMOTE_DISCONNECT, self.session),
            ForeignLock => (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK, self.session ^ 1),
            Unlock => (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK, self.session),
            Suspend => (WM_POWERBROADCAST, PBT_APMSUSPEND, 0),
            Automatic => (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC, 0),
            Resume => (WM_POWERBROADCAST, PBT_APMRESUMESUSPEND, 0),
            Status => (WM_POWERBROADCAST, PBT_APMPOWERSTATUSCHANGE, 0),
            Close => (WM_CLOSE, 0, 0),
        };
        // SAFETY: target only our own window on this thread. Queue scalar
        // WTS messages to exercise the pump. Deliver the remaining messages
        // synchronously, with no pointers or broadcasts.
        unsafe {
            if message == WM_WTSSESSION_CHANGE {
                assert_ne!(
                    PostMessageW(self.hwnd, message, reason as usize, data as isize),
                    0
                );
            } else {
                SendMessageW(self.hwnd, message, reason as usize, data as isize);
            }
        }
    }

    pub(super) fn locked(&self) -> bool {
        self.locked.get()
    }

    /// Inspect only the current process session. Never copy names or other
    /// personal data returned in the remaining WTS record.
    pub(super) fn interactive(&self) -> Option<bool> {
        if self.session == 0 {
            return None;
        }
        let mut buffer = null_mut();
        let mut bytes = 0;
        // SAFETY: out parameters are writable. On success WTS owns an
        // allocation of bytes reported by the API, released below exactly once.
        unsafe {
            if WTSQuerySessionInformationW(
                WTS_CURRENT_SERVER_HANDLE,
                self.session,
                WTSSessionInfoEx,
                &mut buffer,
                &mut bytes,
            ) == 0
                || buffer.is_null()
            {
                return None;
            }
            let info = buffer.cast::<WTSINFOEXW>();
            // SAFETY: length is checked before any access. Level 1 selects
            // this union arm. Read only individual scalar fields, unaligned.
            let result = if bytes as usize >= size_of::<WTSINFOEXW>()
                && (&raw const (*info).Level).read_unaligned() == 1
            {
                let data = &raw const (*info).Data.WTSInfoExLevel1;
                let session = (&raw const (*data).SessionId).read_unaligned();
                let state = (&raw const (*data).SessionState).read_unaligned();
                let flags = (&raw const (*data).SessionFlags).read_unaligned();
                match (session == self.session && state == WTSActive, flags as u32) {
                    (true, WTS_SESSIONSTATE_UNLOCK) => Some(true),
                    (true, WTS_SESSIONSTATE_LOCK) => Some(false),
                    _ => None,
                }
            } else {
                None
            };
            WTSFreeMemory(buffer.cast());
            result
        }
    }

    pub(super) fn drain(&self, mut apply: impl FnMut(Event)) -> bool {
        let mut msg = MSG::default();
        for _ in 0..64 {
            // SAFETY: live same-thread window and writable message storage.
            // Peek also dispatches pending synchronous messages.
            if unsafe { PeekMessageW(&mut msg, self.hwnd, 0, 0, PM_REMOVE) } == 0 {
                loop {
                    match self.receiver.try_recv() {
                        Ok(event) => apply(event),
                        Err(TryRecvError::Empty) => return true,
                        Err(TryRecvError::Disconnected) => return false,
                    }
                }
            }
            if msg.message == WM_QUIT {
                break;
            }
            if msg.hwnd == self.hwnd
                && matches!(
                    msg.message,
                    WM_WTSSESSION_CHANGE | WM_POWERBROADCAST | WM_CLOSE
                )
            {
                // SAFETY: dispatch only our own selected messages, never timer callbacks.
                unsafe {
                    DispatchMessageW(&msg);
                }
            }
        }
        ROUTE.with(|slot| slot.set(None));
        false
    }

    fn release(&mut self) -> bool {
        if self.module.is_null() {
            return true;
        }
        ROUTE.with(|slot| slot.set(None));
        // SAFETY: reverse order on the creating thread. Each handle is
        // acquired at most once and consumed even when cleanup reports failure.
        unsafe {
            let mut ok = !self.registered || WTSUnRegisterSessionNotification(self.hwnd) != 0;
            ok &= self.hwnd.is_null() || DestroyWindow(self.hwnd) != 0;
            ok &= UnregisterClassW(CLASS, self.module) != 0;
            self.module = null_mut();
            ok
        }
    }

    pub(super) fn close(mut self) {
        assert!(self.release());
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.release();
    }
}
