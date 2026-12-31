use super::Result;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    sync::atomic::{AtomicU8, AtomicUsize, Ordering},
    time::Duration,
};

static PAUSE: AtomicU8 = AtomicU8::new(0);
pub static EPOCH: AtomicUsize = AtomicUsize::new(0);
pub fn sleeping() -> bool {
    PAUSE.load(Ordering::SeqCst) != 0
}
pub fn restart() {
    EPOCH.fetch_add(1, Ordering::SeqCst);
}
extern "C" fn signal(mask: u8, paused: bool) {
    let before = if paused {
        PAUSE.fetch_or(mask, Ordering::SeqCst)
    } else {
        PAUSE.fetch_and(!mask, Ordering::SeqCst)
    };
    if (before & mask != 0) != paused {
        restart();
    }
}

#[cfg(windows)]
pub fn observe(window: &tao::window::Window) -> Result<()> {
    use tao::platform::windows::WindowExtWindows;
    use windows::{
        core::GUID,
        Win32::{
            Foundation::{HANDLE, HWND},
            System::Power::{RegisterPowerSettingNotification, POWERBROADCAST_SETTING},
            UI::WindowsAndMessaging::*,
        },
    };
    type Callback = unsafe extern "system" fn(isize, u32, usize, isize, usize, usize) -> isize;
    #[link(name = "comctl32")]
    extern "system" {
        fn SetWindowSubclass(window: isize, callback: Callback, tag: usize, data: usize) -> i32;
        fn DefSubclassProc(window: isize, msg: u32, wp: usize, lp: isize) -> isize;
    }
    const DISPLAY: GUID = GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);
    unsafe extern "system" fn callback(
        hwnd: isize,
        msg: u32,
        wp: usize,
        lp: isize,
        _: usize,
        _: usize,
    ) -> isize {
        if crate::tray::handle(HWND(hwnd as _), msg, wp, lp) {
            return 0;
        }
        if msg == WM_POWERBROADCAST {
            match wp as u32 {
                PBT_APMSUSPEND => signal(1, true),
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMECRITICAL | PBT_APMRESUMESUSPEND => {
                    signal(1, false)
                }
                PBT_POWERSETTINGCHANGE if lp != 0 => {
                    let setting = (lp as *const POWERBROADCAST_SETTING).read_unaligned();
                    let guid = setting.PowerSetting;
                    if guid == DISPLAY && setting.DataLength >= 4 {
                        signal(2, setting.Data[0] == 0);
                    }
                }
                _ => (),
            }
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
    unsafe {
        let hwnd = HWND(window.hwnd() as _);
        if SetWindowSubclass(window.hwnd(), callback, 77, 0) == 0 {
            return Err("Windows-Energieereignisse nicht verfügbar.".into());
        }
        // Both notifications and the subclass have the lifetime of the only window.
        let _ =
            RegisterPowerSettingNotification(HANDLE(hwnd.0), &DISPLAY, DEVICE_NOTIFY_WINDOW_HANDLE);
    }
    Ok(())
}
#[cfg(target_os = "macos")]
pub fn observe(_: &tao::window::Window) -> Result<()> {
    extern "C" {
        fn rl_observe(cb: extern "C" fn(u8, bool));
    }
    unsafe {
        rl_observe(signal);
    }
    Ok(())
}

// WLED 0.14 plays DDP at the last brightness even when its background effect
// is off. Arm this once before streaming, so a suspended host needs no network
// connection to switch the LEDs off. Never change flash or the boot preset.
#[derive(Default)]
pub struct Background {
    restore: Option<SocketAddr>,
}
impl Background {
    pub fn arm(&mut self, mut addr: SocketAddr) -> Result<()> {
        if addr.ip().is_loopback() {
            return Ok(());
        }
        if !(matches!(addr.ip(),std::net::IpAddr::V4(v) if v.is_private()||v.is_link_local())) {
            return Err("Für Standby eine lokale WLED-Adresse verwenden.".into());
        }
        addr.set_port(80);
        let state = request(addr, None)?;
        if !state["seg"].is_array() || !state["lor"].is_number() || !state["on"].is_boolean() {
            return Err("WLED-Status unvollständig".into());
        }
        if state["on"] == true {
            self.restore = Some(addr);
            let result = request(addr, Some(r#"{"on":false,"tt":0,"udpn":{"nn":true}}"#))?;
            if result["success"] != true {
                return Err("WLED-Ausschalten nicht bestätigt".into());
            }
            std::thread::sleep(Duration::from_millis(85));
        }
        Ok(())
    }
    pub fn restore(&mut self) {
        if let Some(addr) = self.restore.take() {
            let _ = request(
                addr,
                Some(r#"{"live":false,"on":true,"tt":0,"udpn":{"nn":true}}"#),
            );
        }
    }
}
fn request(addr: SocketAddr, body: Option<&str>) -> Result<serde_json::Value> {
    let timeout = Duration::from_millis(1250);
    let mut conn = TcpStream::connect_timeout(&addr, timeout)?;
    conn.set_read_timeout(Some(timeout))?;
    conn.set_write_timeout(Some(timeout))?;
    let verb = if body.is_some() { "POST" } else { "GET" };
    let data = body.unwrap_or("");
    let message = format!("{verb} /json/state HTTP/1.0\r\nHost: {}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{data}",addr.ip(),data.len());
    conn.write_all(message.as_bytes())?;
    read_response(conn)
}

fn read_response(stream: impl Read) -> Result<serde_json::Value> {
    const LIMIT: usize = 65536;
    let mut reader = BufReader::new(stream).take(8192);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    if line.split_whitespace().nth(1) != Some("200") {
        return Err("WLED-Status nicht verfügbar".into());
    }
    let mut length = None;
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Err("Unvollständiger WLED-Antwortkopf".into());
        }
        if line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((key, value)) = line.split_once(':') {
            if key.eq_ignore_ascii_case("Content-Length") {
                let n = value.trim().parse::<usize>()?;
                if n > LIMIT || length.replace(n).is_some() {
                    return Err("Ungültige WLED-Antwortlänge".into());
                }
            }
        }
    }
    // WLED 0.14.4 can keep the socket open even with Connection: close.
    // Preserve any prefetched body bytes in the original BufReader.
    let mut body = reader.into_inner();
    let mut payload = Vec::new();
    if let Some(n) = length {
        payload.resize(n, 0);
        body.read_exact(&mut payload)?;
    } else {
        body.take((LIMIT + 1) as u64).read_to_end(&mut payload)?;
        if payload.len() > LIMIT {
            return Err("WLED-Antwort zu groß".into());
        }
    }
    Ok(serde_json::from_slice(&payload)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_completes_without_tcp_close() {
        struct OpenSocket;
        impl Read for OpenSocket {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::TimedOut.into())
            }
        }
        let head = b"HTTP/1.0 200 OK\r\ncontent-length: 11\r\nConnection: close\r\n\r\n{\"on";
        let input = head.as_slice().chain(&b"\":true}"[..]).chain(OpenSocket);
        assert_eq!(read_response(input).unwrap()["on"], true);
    }

    #[test]
    fn response_rejects_truncated_and_oversized_bodies() {
        for size in [4, 65537, usize::MAX] {
            let raw = format!("HTTP/1.0 200 OK\r\nContent-Length: {size}\r\n\r\n{{}}");
            assert!(read_response(raw.as_bytes()).is_err());
        }
    }

    #[test]
    fn response_without_length_can_end_at_eof() {
        let raw = b"HTTP/1.0 200 OK\r\n\r\n{\"success\":true}";
        assert_eq!(read_response(raw.as_slice()).unwrap()["success"], true);
    }

    #[test]
    fn combined_display_and_system_sleep() {
        super::signal(1, true);
        super::signal(2, true);
        assert!(super::sleeping());
        super::signal(1, false);
        assert!(super::sleeping());
        super::signal(2, false);
        assert!(!super::sleeping());
    }
}
