//! Windows: a low-level keyboard hook. The rest is not ported yet.

use std::cell::RefCell;
use std::ptr;
use std::sync::mpsc;
use std::thread::JoinHandle;

use upstroke_sound::Key;
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_UP, MSG,
    PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WM_QUIT,
};

use crate::{ListenError, OutputFacts, RawKey, keymap};

pub fn request_listen() {}

pub fn open_listen_settings() {}

pub fn secure_input_active() -> bool {
    false
}

pub fn microphone_in_use() -> bool {
    false
}

pub fn output_facts(_uid: Option<&str>) -> OutputFacts {
    OutputFacts::default()
}

pub fn autostart_enabled() -> bool {
    false
}

pub fn set_autostart(_on: bool) -> Result<(), String> {
    Err("Open at login is not supported on Windows yet".into())
}

pub fn set_dock_visible(_visible: bool) {}

pub fn bundled() -> bool {
    false
}

struct Hook {
    on_key: Box<dyn FnMut(RawKey) + Send>,
    /// Usages currently down, to filter auto-repeat.
    down: [u64; 4],
}

thread_local! {
    // The hook procedure has no user pointer; it runs on the thread that installed it.
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

pub struct Listener {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: the thread created its message queue before reporting ready.
        let posted = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) };
        if posted != 0
            && let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::error!("the key listener thread panicked");
        }
    }
}

pub fn can_listen() -> bool {
    true
}

pub fn listen(on_key: Box<dyn FnMut(RawKey) + Send>) -> Result<Listener, ListenError> {
    let (ready, started) = mpsc::sync_channel(1);
    let thread = std::thread::Builder::new()
        .name("upstroke-keys".into())
        .spawn(move || run(on_key, &ready))
        .map_err(|e| ListenError::Failed(e.to_string()))?;
    match started.recv() {
        Ok(Ok(thread_id)) => Ok(Listener {
            thread_id,
            thread: Some(thread),
        }),
        Ok(Err(e)) => Err(e),
        Err(_) => Err(ListenError::Failed("the listener thread died".into())),
    }
}

fn run(on_key: Box<dyn FnMut(RawKey) + Send>, ready: &mpsc::SyncSender<Result<u32, ListenError>>) {
    HOOK.set(Some(Hook {
        on_key,
        down: [0; 4],
    }));
    // SAFETY: returns a pseudo handle for this thread.
    let this_thread = unsafe { GetCurrentThread() };
    // SAFETY: valid handle and priority value.
    unsafe { SetThreadPriority(this_thread, THREAD_PRIORITY_HIGHEST) };
    // SAFETY: `MSG` is plain data.
    let mut message: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: creates this thread's message queue without taking anything from it.
    unsafe { PeekMessageW(&raw mut message, ptr::null_mut(), 0, 0, PM_NOREMOVE) };
    // SAFETY: handle of the running executable.
    let module = unsafe { GetModuleHandleW(ptr::null()) };
    // SAFETY: the procedure has the required signature and lives for the whole program.
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(procedure), module, 0) };
    if hook.is_null() {
        let error = std::io::Error::last_os_error().to_string();
        let _ = ready.send(Err(ListenError::Failed(error)));
        return;
    }
    // SAFETY: no preconditions.
    let thread_id = unsafe { GetCurrentThreadId() };
    let _ = ready.send(Ok(thread_id));
    // SAFETY: `message` is valid for writes. Returns 0 on WM_QUIT, -1 on error.
    while unsafe { GetMessageW(&raw mut message, ptr::null_mut(), 0, 0) } > 0 {}
    // SAFETY: `hook` was installed by this thread.
    unsafe { UnhookWindowsHookEx(hook) };
    HOOK.set(None);
}

unsafe extern "system" fn procedure(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for HC_ACTION, `lparam` points to a KBDLLHOOKSTRUCT for this call.
        let event = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        handle(event);
    }
    // SAFETY: passes the arguments through unchanged.
    unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) }
}

fn handle(event: &KBDLLHOOKSTRUCT) {
    let usage = u16::try_from(event.scanCode)
        .ok()
        .and_then(|scan| keymap::windows(scan, event.flags & LLKHF_EXTENDED != 0));
    let Some(usage) = usage else { return };
    let down = event.flags & LLKHF_UP == 0;
    HOOK.with_borrow_mut(|hook| {
        let Some(hook) = hook else { return };
        let (word, bit) = (usize::from(usage / 64), 1u64 << (usage % 64));
        if down && hook.down[word] & bit != 0 {
            return;
        }
        if down {
            hook.down[word] |= bit;
        } else {
            hook.down[word] &= !bit;
        }
        // The hook time is a millisecond tick count, not the engine's clock.
        (hook.on_key)(RawKey {
            key: Key(usage),
            down,
            at_ns: None,
        });
    });
}
