use std::cell::{Cell, OnceCell};
use tao::window::Window;

pub enum Action {
    Show,
    Hide,
    Toggle,
    Quit,
}
thread_local! {
    static HANDLER: OnceCell<Box<dyn Fn(Action)>> = const { OnceCell::new() };
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static RUNNING: Cell<bool> = const { Cell::new(false) };
}
pub fn install(window: &Window, send: impl Fn(Action) + 'static) -> bool {
    HANDLER.with(|h| {
        let _ = h.set(Box::new(send));
    });
    let active = os::install(window);
    ACTIVE.set(active);
    active
}
pub fn active() -> bool {
    ACTIVE.get()
}
pub fn running(on: bool) {
    RUNNING.set(on);
    #[cfg(target_os = "macos")]
    unsafe {
        os::rl_running(on);
    }
}
fn dispatch(action: Action) {
    HANDLER.with(|h| {
        if let Some(send) = h.get() {
            send(action)
        }
    });
}

#[cfg(windows)]
pub use os::{handle, REOPEN};

#[cfg(windows)]
mod os {
    use super::*;
    use tao::platform::windows::WindowExtWindows;
    use windows::{
        core::w,
        Win32::{
            Foundation::{HWND, LPARAM, POINT, WPARAM},
            UI::{Shell::*, WindowsAndMessaging::*},
        },
    };
    pub const REOPEN: u32 = WM_APP + 420;
    const CALLBACK: u32 = WM_APP + 419;
    thread_local! { static CREATED: Cell<u32> = const { Cell::new(0) }; }

    fn data(hwnd: HWND) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        }
    }
    // Three nested corners, matching the mark in the settings window.
    fn icon() -> windows::core::Result<HICON> {
        let mut pixels = [0u8; 32 * 32 * 4];
        let mut mask = [255u8; 128];
        for (start, color) in [
            (2, [207, 246, 89, 255]),
            (11, [255, 197, 102, 255]),
            (20, [255, 149, 161, 255]),
        ] {
            for y in start..30 {
                for x in start..30 {
                    if (x < start + 4 || y < start + 4) && (x != start || y != start) {
                        let k = (31 - y) * 32 + x;
                        pixels[4 * k..4 * k + 4].copy_from_slice(&color);
                        mask[k / 8] &= !(128 >> (k % 8));
                    }
                }
            }
        }
        unsafe { CreateIcon(None, 32, 32, 1, 32, mask.as_ptr(), pixels.as_ptr()) }
    }
    fn add(hwnd: HWND) -> bool {
        let Ok(icon) = icon() else { return false };
        let mut entry = data(hwnd);
        entry.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
        entry.hIcon = icon;
        entry.uCallbackMessage = CALLBACK;
        for (dst, c) in entry
            .szTip
            .iter_mut()
            .zip("Randlicht · Rechtsklick für Menü".encode_utf16())
        {
            *dst = c;
        }
        unsafe {
            let ok = Shell_NotifyIconW(NIM_ADD, &entry).as_bool();
            let _ = DestroyIcon(icon);
            ok
        }
    }
    pub fn install(window: &Window) -> bool {
        CREATED.set(unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
        let ok = add(HWND(window.hwnd() as _));
        if ok {
            let _ = window.set_skip_taskbar(true);
        }
        ok
    }
    fn menu(hwnd: HWND) {
        unsafe {
            let mut point = POINT::default();
            if GetCursorPos(&mut point).is_err() {
                return;
            }
            let Ok(menu) = CreatePopupMenu() else { return };
            let label = if RUNNING.get() {
                w!("Ausgabe stoppen")
            } else {
                w!("Live starten")
            };
            let _ = AppendMenuW(menu, MF_STRING, 1, w!("Randlicht öffnen"));
            let _ = AppendMenuW(menu, MF_STRING, 2, label);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, 3, w!("Beenden"));
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                point.x,
                point.y,
                None,
                hwnd,
                None,
            )
            .0;
            let _ = DestroyMenu(menu);
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            match cmd {
                1 => dispatch(Action::Show),
                2 => dispatch(Action::Toggle),
                3 => dispatch(Action::Quit),
                _ => (),
            }
        }
    }
    pub fn handle(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> bool {
        if msg != 0 && msg == CREATED.get() {
            ACTIVE.set(add(hwnd));
            if !active() {
                dispatch(Action::Show);
            }
        }
        if msg == REOPEN {
            dispatch(Action::Show);
            return true;
        }
        if !active() {
            return false;
        }
        match msg {
            WM_SYSCOMMAND if wp as u32 & 0xfff0 == SC_MINIMIZE => dispatch(Action::Hide),
            CALLBACK if wp == 1 => match lp as u32 {
                WM_LBUTTONUP => dispatch(Action::Show),
                WM_RBUTTONUP => menu(hwnd),
                _ => (),
            },
            WM_DESTROY => {
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
                }
                ACTIVE.set(false);
                return false;
            }
            _ => return false,
        }
        true
    }
}

#[cfg(target_os = "macos")]
mod os {
    use super::*;
    extern "C" {
        fn rl_tray(cb: extern "C" fn(i32)) -> bool;
        pub fn rl_running(on: bool);
    }
    extern "C" fn action(command: i32) {
        match command {
            1 => dispatch(Action::Show),
            2 => dispatch(Action::Toggle),
            3 => dispatch(Action::Quit),
            4 => dispatch(Action::Hide),
            _ => (),
        }
    }
    pub fn install(_: &Window) -> bool {
        unsafe { rl_tray(action) }
    }
}
