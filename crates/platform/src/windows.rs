//! Windows: a low-level keyboard hook, start at login, microphone use and the single instance.
//! Output facts are not read: WASAPI is COM, which `windows-sys` does not cover.

use std::cell::RefCell;
use std::ptr;
use std::sync::mpsc;
use std::thread::JoinHandle;

use upstroke_sound::Key;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, GetLastError, HANDLE,
    LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_SZ, RRF_RT_REG_QWORD, RRF_RT_REG_SZ, RegCloseKey,
    RegDeleteKeyValueW, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, RegSetKeyValueW,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, GetCurrentThread, GetCurrentThreadId, SetEvent, SetThreadPriority,
    THREAD_PRIORITY_HIGHEST, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, CallNextHookEx, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT,
    LLKHF_EXTENDED, LLKHF_INJECTED, LLKHF_UP, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_QUIT,
};

use crate::winlogic::{self, KeyFilter};
use crate::{ListenError, OutputFacts, RawKey, keymap};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Upstroke";
const MICROPHONE_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
/// installer/upstroke.iss waits for this mutex: the names must match.
const MUTEX_NAME: &str = "UpstrokeRunning";
/// Set by a second start to ask the first for its window.
const SHOW_NAME: &str = "UpstrokeShow";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn request_listen() {}

pub fn open_listen_settings() {}

pub fn secure_input_active() -> bool {
    false
}

pub fn output_facts(_uid: Option<&str>) -> OutputFacts {
    OutputFacts::default()
}

pub fn set_dock_visible(_visible: bool) {}

/// There are no app bundles: any copy of the executable may start at login.
pub fn bundled() -> bool {
    true
}

/// An open registry key, closed on drop.
struct RegKey(HKEY);

impl RegKey {
    fn open(path: &str) -> Option<Self> {
        let path = wide(path);
        let mut key: HKEY = ptr::null_mut();
        // SAFETY: `path` is NUL-terminated and `key` is valid for writes.
        let status =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ, &raw mut key) };
        (status == ERROR_SUCCESS).then_some(Self(key))
    }

    /// Name of the subkey at `index`, NUL-terminated; `None` past the last one.
    fn subkey(&self, index: u32) -> Option<[u16; 256]> {
        // A key name is at most 255 characters.
        let mut name = [0u16; 256];
        let mut len = 256u32;
        // SAFETY: the key is open and `name` holds `len` characters; the rest is not asked for.
        let status = unsafe {
            RegEnumKeyExW(
                self.0,
                index,
                name.as_mut_ptr(),
                &raw mut len,
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        (status == ERROR_SUCCESS).then_some(name)
    }

    fn qword(&self, subkey: &[u16], value: &[u16]) -> Option<u64> {
        let mut data = 0u64;
        let mut size = 8u32;
        // SAFETY: the key is open, both names are NUL-terminated and `data` holds `size` bytes.
        let status = unsafe {
            RegGetValueW(
                self.0,
                subkey.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_QWORD,
                ptr::null_mut(),
                (&raw mut data).cast(),
                &raw mut size,
            )
        };
        (status == ERROR_SUCCESS).then_some(data)
    }
}

impl Drop for RegKey {
    fn drop(&mut self) {
        // SAFETY: opened by `open`, closed once.
        unsafe { RegCloseKey(self.0) };
    }
}

/// Whether any app listed under `path` is recording; a missing key means none.
fn any_recording(path: &str) -> bool {
    let Some(key) = RegKey::open(path) else {
        return false;
    };
    let (start, stop) = (wide("LastUsedTimeStart"), wide("LastUsedTimeStop"));
    (0..)
        .map_while(|i| key.subkey(i))
        .any(|app| winlogic::recording(key.qword(&app, &start), key.qword(&app, &stop)))
}

/// Read from the privacy settings' record of who used the microphone and when.
pub fn microphone_in_use() -> bool {
    // Store apps sit directly under the key, all others under `NonPackaged`.
    any_recording(MICROPHONE_KEY) || any_recording(&format!(r"{MICROPHONE_KEY}\NonPackaged"))
}

fn exe_path() -> Result<String, String> {
    std::env::current_exe()
        .map_err(|e| e.to_string())?
        .into_os_string()
        .into_string()
        .map_err(|path| format!("the program path is not valid Unicode: {path:?}"))
}

pub fn autostart_enabled() -> bool {
    let (path, value) = (wide(RUN_KEY), wide(RUN_VALUE));
    let mut data = [0u16; 2048];
    let mut size = 4096u32;
    // SAFETY: both names are NUL-terminated and `data` holds `size` bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            data.as_mut_ptr().cast(),
            &raw mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return false;
    }
    let len = data.iter().position(|&c| c == 0).unwrap_or(data.len());
    exe_path().is_ok_and(|exe| winlogic::starts(&String::from_utf16_lossy(&data[..len]), &exe))
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let (path, value) = (wide(RUN_KEY), wide(RUN_VALUE));
    let status = if on {
        let command = wide(&winlogic::run_command(&exe_path()?));
        let bytes = u32::try_from(command.len() * 2).map_err(|e| e.to_string())?;
        // SAFETY: the names are NUL-terminated and `command` holds `bytes` bytes.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                value.as_ptr(),
                REG_SZ,
                command.as_ptr().cast(),
                bytes,
            )
        }
    } else {
        // SAFETY: both names are NUL-terminated.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, path.as_ptr(), value.as_ptr()) }
    };
    match status {
        ERROR_SUCCESS => Ok(()),
        // Turning off what was never on.
        ERROR_FILE_NOT_FOUND if !on => Ok(()),
        code => Err(std::io::Error::from_raw_os_error(code.cast_signed()).to_string()),
    }
}

/// Holds the named mutex and event until dropped (or the process exits).
pub struct Instance {
    mutex: HANDLE,
    show: HANDLE,
}

impl Instance {
    /// Whether a second start has asked for the window since the last call.
    pub fn show_requested(&self) -> bool {
        // SAFETY: a null handle only makes the call fail; a zero timeout never blocks.
        unsafe { WaitForSingleObject(self.show, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        for handle in [self.mutex, self.show] {
            if !handle.is_null() {
                // SAFETY: created by `claim_instance`, closed once.
                unsafe { CloseHandle(handle) };
            }
        }
    }
}

/// `None` when another copy already runs in this logon session; it is asked to show its window.
pub fn claim_instance() -> Option<Instance> {
    let (mutex_name, show_name) = (wide(MUTEX_NAME), wide(SHOW_NAME));
    // Before the mutex, so whoever finds the mutex taken has an event to set. Auto-reset.
    // SAFETY: the name is NUL-terminated; null attributes are the defaults.
    let show = unsafe { CreateEventW(ptr::null(), 0, 0, show_name.as_ptr()) };
    // SAFETY: as above.
    let mutex = unsafe { CreateMutexW(ptr::null(), 0, mutex_name.as_ptr()) };
    // SAFETY: reads the thread's last error, right after the call that set it.
    let taken = !mutex.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let instance = Instance { mutex, show };
    if taken {
        // This process was just started by the user, so it may pass the foreground on.
        // SAFETY: no preconditions.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        // SAFETY: a null handle only makes the call fail.
        unsafe { SetEvent(instance.show) };
        return None;
    }
    if mutex.is_null() {
        log::warn!("cannot create the running mutex; the installer will not wait for this app");
    }
    Some(instance)
}

struct Hook {
    on_key: Box<dyn FnMut(RawKey) + Send>,
    filter: KeyFilter,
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
        filter: KeyFilter::default(),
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
    // Sounds follow the physical keys. Programs inject keys too: input methods such as Unikey
    // retype accented letters, and their `VK_PACKET` events carry a character in `scanCode`.
    if event.flags & LLKHF_INJECTED != 0 {
        return;
    }
    // The extra left Ctrl that AltGr produces has scan code 0x21D, which is not in the table.
    let usage = u16::try_from(event.scanCode)
        .ok()
        .and_then(|scan| keymap::windows(scan, event.flags & LLKHF_EXTENDED != 0));
    let Some(usage) = usage else { return };
    let down = event.flags & LLKHF_UP == 0;
    HOOK.with_borrow_mut(|hook| {
        let Some(hook) = hook else { return };
        if !hook.filter.accept(usage, down, event.time) {
            return;
        }
        // The hook time is a millisecond tick count, not the engine's clock.
        (hook.on_key)(RawKey {
            key: Key(usage),
            down,
            at_ns: None,
        });
    });
}
