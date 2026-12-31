#![cfg_attr(windows, windows_subsystem = "windows")]
mod bars;
mod config;
mod gui;
mod light;
#[cfg(windows)]
#[path = "win.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod platform;
mod power;
mod startup;
mod tray;
use config::{list, number, setup, Settings};
use light::*;
use platform::{Capture, Timer};
use std::net::{ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use std::{env, path::PathBuf, thread};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(Clone, serde::Serialize)]
struct Screen {
    id: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    name: String,
}
static LATEST: std::sync::Mutex<Option<Settings>> = std::sync::Mutex::new(None);
fn publish(c: &Settings) {
    let mut latest = LATEST.lock().unwrap();
    let changed = latest.as_ref().is_some_and(|old| {
        let p = old.profile();
        let q = c.profile();
        (p.fps, p.depth, p.smooth, p.cutoff, p.bars) != (q.fps, q.depth, q.smooth, q.cutoff, q.bars)
    });
    *latest = Some(c.clone());
    if changed {
        power::restart();
    }
    for (level, strip) in LEVELS.iter().zip(&c.strips) {
        level.store(strip.level, Ordering::Relaxed);
    }
}
static STOP: AtomicBool = AtomicBool::new(false);
static LEVELS: [std::sync::atomic::AtomicU8; 2] =
    [const { std::sync::atomic::AtomicU8::new(0) }; 2];
fn prepare(c: &Settings) {
    STOP.store(false, Ordering::Relaxed);
    publish(c);
}

fn connect(host: &str) -> Result<UdpSocket> {
    let addr = (host, 4048)
        .to_socket_addrs()?
        .find(|a| a.is_ipv4() && !a.ip().is_multicast() && !a.ip().is_unspecified())
        .ok_or("Bitte eine gültige IPv4-Adresse verwenden.")?;
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.connect(addr)?;
    Ok(socket)
}
struct Channel {
    capture: Option<Capture>,
    zones: Vec<Zone>,
    raw: Vec<Rgb>,
    updates: u64,
}
fn run(c: &Settings, screens: &[Screen], mode: &str, mut notify: impl FnMut(String)) -> Result<()> {
    let mut background = power::Background::default();
    if mode != "--run" {
        return session(
            c,
            screens,
            mode,
            power::EPOCH.load(Ordering::SeqCst),
            &mut notify,
            &mut background,
        );
    }
    let mut retry = false;
    let mut asleep = false;
    while !STOP.load(Ordering::Relaxed) {
        if power::sleeping() {
            if !asleep {
                notify("sleep".into());
                asleep = true;
            }
            thread::sleep(Duration::from_millis(200));
            continue;
        }
        let epoch = power::EPOCH.load(Ordering::SeqCst);
        if asleep || retry {
            notify("reconnect".into());
            if !wait_retry(epoch, if asleep { 12 } else { 25 }) {
                continue;
            }
        }
        let current = LATEST.lock().unwrap().clone().unwrap_or_else(|| c.clone());
        let res = platform::screens().and_then(|mut monitors| {
            monitors.sort_by_key(|s| (s.x, s.y, s.id));
            session(
                &current,
                &monitors,
                mode,
                epoch,
                &mut notify,
                &mut background,
            )
        });
        asleep = false;
        retry = res.is_err();
        if let Err(e) = res {
            if !STOP.load(Ordering::Relaxed) && !power::sleeping() {
                notify(format!("retry:{e}"));
            }
        }
        if !retry && !power::sleeping() && !STOP.load(Ordering::Relaxed) {
            wait_retry(power::EPOCH.load(Ordering::SeqCst), 2);
        }
    }
    if !power::sleeping() {
        background.restore();
    }
    Ok(())
}
fn wait_retry(epoch: usize, steps: u8) -> bool {
    for _ in 0..steps {
        if STOP.load(Ordering::Relaxed) || epoch != power::EPOCH.load(Ordering::SeqCst) {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
    true
}
fn session(
    c: &Settings,
    screens: &[Screen],
    mode: &str,
    epoch: usize,
    notify: &mut impl FnMut(String),
    background: &mut power::Background,
) -> Result<()> {
    let test = mode == "--test";
    let bench = mode == "--bench";
    c.describe();
    let socket = if bench { None } else { Some(connect(&c.host)?) };
    let mut ddp = Ddp::default();
    let mut channels = vec![];
    let mut colors = vec![[0; 3]; c.strips.iter().map(Strip::len).sum()];
    for s in &c.strips {
        let zones = s.zones(c.profile().depth);
        let capture = if test {
            None
        } else {
            let screen = screens
                .get(s.screen - 1)
                .ok_or("Monitor fehlt. Bitte Zuordnung prüfen.")?;
            Some(Capture::new(
                screen,
                &zones,
                c.profile().fps,
                c.profile().bars,
            )?)
        };
        channels.push(Channel {
            capture,
            zones,
            raw: vec![[0; 3]; s.len()],
            updates: 0,
        });
    }
    if test {
        println!("\n  10 s Lichttest. Erst Ausgang 1 rot, Ausgang 2 blau.\n  Dann oben rot, rechts grün, unten blau, links gelb.\n  Ein weißer Punkt wandert ab der ersten LED in Laufrichtung.");
    } else if bench {
        println!("\n  5 s lokaler Test. Kein Netzwerk, keine gespeicherten Bilder.");
    } else {
        println!("\n  Livebetrieb. Zum Stoppen Strg+C drücken (Mac ebenfalls Ctrl+C).");
    }
    if mode == "--run" && !power::sleeping() && epoch == power::EPOCH.load(Ordering::SeqCst) {
        if let Err(e) = background.arm(socket.as_ref().unwrap().peer_addr()?) {
            if let Some(err) = e.downcast_ref::<std::io::Error>() {
                let reason = match err.kind() {
                    std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => {
                        "Zeitüberschreitung bei der Statusabfrage"
                    }
                    std::io::ErrorKind::ConnectionRefused => "HTTP-Verbindung abgelehnt",
                    _ => "Verbindung unterbrochen",
                };
                return Err(format!("WLED {} · {reason}", c.host).into());
            }
            notify(format!(
                "warn:Standby nicht bestätigt ({e}). WLED-HTTP-Zugriff prüfen."
            ));
        }
    }
    let _timer = Timer::start();
    let period = Duration::from_secs_f64(1. / if test { 30. } else { c.profile().fps as f64 });
    let start = Instant::now();
    let mut next = start;
    let (mut ticks, mut sent, mut active) = (0u64, 0u64, 0u64);
    let mut work = Duration::ZERO;
    while !STOP.load(Ordering::Relaxed) {
        if power::sleeping() || epoch != power::EPOCH.load(Ordering::SeqCst) {
            if power::sleeping() {
                if let Some(sock) = &socket {
                    colors.fill([0; 3]);
                    let _ = ddp.send(sock, &colors);
                }
            }
            break;
        }
        let begin = Instant::now();
        if begin.saturating_duration_since(next) > Duration::from_secs(3) {
            break;
        }
        let t = begin.duration_since(start).as_secs_f64();
        if (test && t >= 10.) || (bench && t >= 5.) {
            break;
        }
        let mut pos = 0;
        let mut ready = true;
        let mut changed = false;
        for (i, (ch, s)) in channels.iter_mut().zip(&c.strips).enumerate() {
            let out = &mut colors[pos..pos + s.len()];
            let level = LEVELS[i].load(Ordering::Relaxed);
            pos += s.len();
            if let Some(cap) = &mut ch.capture {
                if cap.read(&mut ch.raw)? {
                    ch.updates += 1;
                    changed = true;
                }
                ready &= ch.updates > 0;
                for (p, &rgb) in out.iter_mut().zip(&ch.raw) {
                    *p = adjust(
                        rgb,
                        *p,
                        level,
                        c.profile().cutoff,
                        if ch.updates <= 1 {
                            0
                        } else {
                            c.profile().smooth
                        },
                    );
                }
            } else {
                for (idx, p) in out.iter_mut().enumerate() {
                    *p = adjust(pattern(t, i, idx, &ch.zones), [0; 3], level.min(35), 0, 0);
                }
            }
        }
        if !ready && t > 4. {
            return Err("Kein Bild. Aufnahmeberechtigung und Monitorauswahl prüfen.".into());
        }
        if ready {
            if let Some(sock) = &socket {
                ddp.send(sock, &colors)?;
                sent += 1;
                if sent == 1 {
                    notify("active".into());
                }
            }
        }
        let elapsed = begin.elapsed();
        if changed {
            active += 1;
            work += elapsed;
        }
        ticks += 1;
        next += period;
        let now = Instant::now();
        if next > now {
            thread::sleep(next - now);
        } else {
            next = now;
        }
    }
    if bench {
        if active > 0 {
            notify(format!(
                "{:.1} Durchläufe/s · {:.2} ms je Durchlauf mit neuem Bild",
                ticks as f64 / start.elapsed().as_secs_f64(),
                work.as_secs_f64() * 1000. / active as f64
            ));
        }
        println!(
            "\n  {:.1} Durchläufe/s",
            ticks as f64 / start.elapsed().as_secs_f64()
        );
        if active > 0 {
            println!(
                "  {:.2} ms mittlere Rechenzeit pro Durchlauf mit neuem Bild",
                work.as_secs_f64() * 1000. / active as f64
            );
        }
        for (ch, s) in channels.iter().zip(&c.strips) {
            println!("  Monitor {}    {} neue Bilder", s.screen, ch.updates);
        }
    } else {
        println!("\n  Beendet. {sent} Bilder per UDP gesendet.");
    }
    Ok(())
}
fn settings_path() -> Result<PathBuf> {
    let exe = env::current_exe()?;
    #[cfg(target_os = "macos")]
    if exe.parent().is_some_and(|p| p.ends_with("Contents/MacOS")) {
        let home = env::var_os("HOME").ok_or("Benutzerordner fehlt")?;
        let dir = PathBuf::from(home).join("Library/Application Support/Randlicht");
        std::fs::create_dir_all(&dir)?;
        return Ok(dir.join("Randlicht.json"));
    }
    Ok(exe.with_file_name("Randlicht.json"))
}
fn app(args: &[String]) -> Result<()> {
    let mut mode = args.get(1).map(String::as_str).unwrap_or("");
    if mode == "--help" {
        println!("  --gui   --console   --list   --setup   --test   --run   --bench   [--config DATEI]   --enable-autostart   --disable-autostart");
        return Ok(());
    }
    let path = match args.len() {
        1 | 2 => settings_path()?,
        4 if args[2] == "--config" => PathBuf::from(&args[3]),
        _ => return Err("Aufruf mit --help prüfen.".into()),
    };
    #[cfg(windows)]
    platform::dpi();
    if mode == "--enable-autostart" || mode == "--disable-autostart" {
        return startup::set(mode == "--enable-autostart");
    }
    if mode == "--migrate" {
        let c = Settings::load(&path)?.ok_or("Keine bestehende Konfiguration")?;
        return c.save(&path);
    }
    let graphical = args.len() == 1 || mode == "--gui" || mode == "--autostart";
    if !graphical {
        platform::init()?;
    }
    let mut screens = platform::screens().or_else(|e| {
        if mode == "--autostart" {
            Ok(Vec::new())
        } else {
            Err(e)
        }
    })?;
    screens.sort_by_key(|s| (s.x, s.y, s.id));
    if mode == "--list" {
        list(&screens);
        return Ok(());
    }
    if screens.is_empty() && mode != "--autostart" {
        return Err("Kein aktiver Bildschirm gefunden.".into());
    }
    if graphical {
        return gui::open(path, screens, mode == "--autostart");
    }
    let menu = mode == "--console";
    let mut config = Settings::load(&path)?;
    if mode == "--bench" && config.is_none() && args.len() == 2 {
        config = Some(Settings {
            host: "offline".into(),
            strips: (1..=screens.len().min(2))
                .map(|screen| Strip {
                    screen,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        });
    }
    loop {
        if menu {
            if let Some(c) = &config {
                c.describe();
                println!("\n  1   Live starten\n  2   Lichttest\n  3   Einstellungen\n  4   Lokaler Leistungstest\n  0   Beenden\n");
                let choice = number("Auswahl", 1, 0, 4)?;
                if choice == 0 {
                    return Ok(());
                }
                mode = ["", "--run", "--test", "--setup", "--bench"][choice];
            } else {
                mode = "--setup";
            }
        }
        match mode {
            "--setup" => {
                let c = setup(config.take().unwrap_or_default(), &screens)?;
                c.save(&path)?;
                println!("\n  Gespeichert in {}", path.display());
                config = Some(c);
            }
            "--run" | "--test" | "--bench" => {
                let c = config
                    .as_ref()
                    .ok_or("Bitte zuerst mit --setup einrichten.")?;
                prepare(c);
                if let Err(e) = run(c, &screens, mode, |_| {}) {
                    if !menu {
                        return Err(e);
                    }
                    eprintln!("\n  Fehler: {e}");
                }
            }
            _ => return Err("Unbekannter Modus. Siehe --help.".into()),
        }
        if !menu {
            return Ok(());
        }
    }
}
fn main() {
    let args: Vec<_> = env::args().collect();
    #[cfg(windows)]
    if args.len() > 1 && !matches!(args[1].as_str(), "--gui" | "--autostart") {
        use windows::Win32::System::Console::*;
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
    println!(
        "\n  RANDLICHT    /    WLED    {}",
        env!("CARGO_PKG_VERSION")
    );
    if let Err(e) = app(&args) {
        eprintln!("\n  Fehler: {e}");
        #[cfg(windows)]
        if args.len() == 1 || matches!(args[1].as_str(), "--gui" | "--autostart") {
            use windows::{
                core::{w, HSTRING},
                Win32::UI::WindowsAndMessaging::*,
            };
            unsafe {
                let _=MessageBoxW(None,&HSTRING::from(format!("{e}\n\nBitte WebView2 und den Schreibzugriff auf den Programmordner prüfen.")),w!("Randlicht"),MB_ICONERROR);
            }
        }
        std::process::exit(1);
    }
}
