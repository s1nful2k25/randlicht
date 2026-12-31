use super::{Result, Screen, Strip};
use std::fs;
use std::io::{self, Write};
use std::path::Path;

#[derive(Debug, PartialEq, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Profile {
    pub fps: u32,
    pub depth: u8,
    pub smooth: u8,
    pub cutoff: u8,
    pub bars: bool,
    pub levels: [u8; 2],
}
pub fn presets() -> [Profile; 4] {
    [
        (60, 7, 20, 5, true),
        (60, 5, 0, 3, false),
        (60, 12, 40, 8, true),
        (30, 8, 60, 5, false),
    ]
    .map(|(fps, depth, smooth, cutoff, bars)| Profile {
        fps,
        depth,
        smooth,
        cutoff,
        bars,
        levels: [65; 2],
    })
}
#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    pub host: String,
    pub active: usize,
    pub profiles: [Profile; 4],
    pub strips: Vec<Strip>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            host: String::new(),
            active: 0,
            profiles: presets(),
            strips: vec![],
        }
    }
}
fn valid_host(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}
fn valid_edges(edges: &[usize; 4]) -> bool {
    edges.iter().all(|&n| n <= 2048) && (1..=2048).contains(&edges.iter().sum::<usize>())
}
impl Settings {
    pub fn profile(&self) -> Profile {
        self.profiles[self.active]
    }
    pub fn remember_levels(&mut self) {
        for (v, s) in self.profiles[self.active]
            .levels
            .iter_mut()
            .zip(&self.strips)
        {
            *v = s.level;
        }
    }
    fn inherit_levels(&mut self) {
        self.remember_levels();
        let levels = self.profile().levels;
        for p in &mut self.profiles {
            p.levels = levels;
        }
    }
    pub fn validate(&self) -> Result<()> {
        if !valid_host(&self.host) {
            return Err("WLED-IP oder Hostname ohne http:// und Port angeben.".into());
        }
        if self.active >= 4
            || self.profiles.iter().any(|p| {
                !(10..=120).contains(&p.fps)
                    || !(1..=30).contains(&p.depth)
                    || p.smooth > 95
                    || p.cutoff > 50
                    || p.levels.iter().any(|&v| v > 100)
            })
        {
            return Err("Ungültiges Profil oder ungültiger Bildwert.".into());
        }
        if !(1..=2).contains(&self.strips.len())
            || (self.strips.len() == 2 && self.strips[0].screen == self.strips[1].screen)
        {
            return Err("Ein oder zwei unterschiedliche Monitore wählen.".into());
        }
        for s in &self.strips {
            if !valid_edges(&s.edges)
                || !(1..=4).contains(&s.corner)
                || s.shift >= s.len()
                || s.level > 100
                || s.screen == 0
            {
                return Err("LED-Zahl, Ecke, Versatz, Monitor oder Helligkeit ungültig.".into());
            }
        }
        Ok(())
    }
    pub fn parse(text: &str) -> Result<Self> {
        if text.trim_start().starts_with('{') {
            let mut v: serde_json::Value = serde_json::from_str(text)?;
            let legacy = v.get("profiles").is_none();
            if legacy {
                let mut defaults = serde_json::to_value(presets())?;
                for field in ["fps", "depth", "smooth", "cutoff"] {
                    defaults[0][field] = v[field].clone();
                }
                v["profiles"] = defaults;
                v["active"] = 0.into();
            }
            let mut settings: Self = serde_json::from_value(v)?;
            if legacy {
                settings.inherit_levels();
            }
            settings.validate()?;
            return Ok(settings);
        }
        let mut c = Self::default();
        for (i, line) in text.lines().enumerate() {
            let items = line
                .split('#')
                .next()
                .unwrap()
                .split_whitespace()
                .collect::<Vec<_>>();
            match items.as_slice() {
                [] => (),
                ["wled", v] => c.host = v.to_string(),
                ["fps", v] => c.profiles[c.active].fps = v.parse()?,
                ["rand_prozent", v] => c.profiles[c.active].depth = v.parse()?,
                ["glaettung", v] => c.profiles[c.active].smooth = v.parse()?,
                ["schwarz", v] => c.profiles[c.active].cutoff = v.parse()?,
                ["ausgang", m, t, r, b, l, corner, dir, shift, level]
                    if matches!(*dir, "0" | "1") =>
                {
                    c.strips.push(Strip {
                        screen: m.parse()?,
                        edges: [t.parse()?, r.parse()?, b.parse()?, l.parse()?],
                        corner: corner.parse()?,
                        clockwise: *dir == "1",
                        shift: shift.parse()?,
                        level: level.parse()?,
                    });
                }
                _ => return Err(format!("Ungültige Konfiguration in Zeile {}", i + 1).into()),
            }
        }
        c.inherit_levels();
        c.validate()?;
        Ok(c)
    }
    pub fn load(path: &Path) -> Result<Option<Self>> {
        if path.try_exists()? {
            return Ok(Some(Self::parse(&fs::read_to_string(path)?)?));
        }
        let legacy = path.with_extension("ini");
        if path.file_name() == Some(std::ffi::OsStr::new("Randlicht.json"))
            && legacy.try_exists()?
        {
            let c = Self::parse(&fs::read_to_string(legacy)?)?;
            c.save(path)?;
            return Ok(Some(c));
        }
        Ok(None)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        let temp = path.with_file_name(format!(".randlicht-{}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        let result = (|| -> Result<()> {
            serde_json::to_writer_pretty(&mut file, self)?;
            file.write_all(b"\n")?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result?;
        Ok(())
    }
    pub fn describe(&self) {
        println!(
            "\n  {}   ·   DDP / 4048   ·   {} FPS   ·   Rand {} %",
            self.host,
            self.profile().fps,
            self.profile().depth
        );
        let mut pos = 0;
        for (i, s) in self.strips.iter().enumerate() {
            println!(
                "  Ausgang {}    Monitor {}    {} LEDs ({} bis {})    {} %",
                i + 1,
                s.screen,
                s.len(),
                pos,
                pos + s.len() - 1,
                s.level
            );
            pos += s.len();
        }
    }
}

fn ask(label: &str, initial: &str) -> Result<String> {
    print!("  {label}");
    if !initial.is_empty() {
        print!(" [{initial}]");
    }
    print!(" > ");
    io::stdout().flush()?;
    let mut reply = String::new();
    if io::stdin().read_line(&mut reply)? == 0 {
        return Err("Eingabe beendet.".into());
    }
    Ok(if reply.trim().is_empty() {
        initial
    } else {
        reply.trim()
    }
    .to_owned())
}
pub fn number(label: &str, value: usize, low: usize, high: usize) -> Result<usize> {
    loop {
        if let Ok(v) = ask(label, &value.clamp(low, high).to_string())?.parse::<usize>() {
            if (low..=high).contains(&v) {
                return Ok(v);
            }
        }
        println!("  Bitte eine ganze Zahl von {low} bis {high} eingeben.");
    }
}
pub fn list(screens: &[Screen]) {
    println!("\n  Bildschirme von links nach rechts");
    for (i, s) in screens.iter().enumerate() {
        println!(
            "  {}   {}    {} × {}    Position ({}, {})",
            i + 1,
            s.name,
            s.w,
            s.h,
            s.x,
            s.y
        );
    }
}
pub fn setup(mut c: Settings, screens: &[Screen]) -> Result<Settings> {
    list(screens);
    println!("\n  Eingabetaste übernimmt den Wert in Klammern.");
    loop {
        c.host = ask("WLED-IP oder Hostname", &c.host)?;
        if valid_host(&c.host) {
            break;
        }
        println!("  Bitte eine Adresse ohne http:// und Port eingeben.");
    }
    let limit = screens.len().min(2);
    let channels = number(
        "Anzahl der Ausgänge",
        if c.strips.is_empty() {
            limit
        } else {
            c.strips.len()
        },
        1,
        limit,
    )?;
    c.strips.resize_with(channels, Strip::default);
    let mut first = 0;
    let mut previous = 0;
    for (i, s) in c.strips.iter_mut().enumerate() {
        println!("\n  Ausgang {}    ·    WLED-Startindex {first}", i + 1);
        loop {
            let default = if s.screen == previous || s.screen > screens.len() {
                if previous == 1 {
                    2
                } else {
                    1
                }
            } else {
                s.screen
            };
            s.screen = number("Bildschirmnummer", default, 1, screens.len())?;
            if s.screen != previous {
                break;
            }
            println!("  Dieser Bildschirm ist schon zugeordnet.");
        }
        previous = s.screen;
        println!("  Von vorne gesehen. Für Seiten ohne LEDs 0 eingeben.");
        loop {
            let [t, r, b, l] = s.edges;
            let input = ask("LEDs oben rechts unten links", &format!("{t} {r} {b} {l}"))?;
            let parsed = input
                .split_whitespace()
                .map(str::parse::<usize>)
                .collect::<std::result::Result<Vec<_>, _>>();
            if let Ok(edges) = parsed {
                if let Ok(arr) = edges.try_into() {
                    if valid_edges(&arr) {
                        s.edges = arr;
                        break;
                    }
                }
            }
            println!("  Vier Zahlen mit Leerzeichen, zusammen 1 bis 2048 LEDs.");
        }
        println!("       1 +----------+ 2\n         |          |\n       4 +----------+ 3");
        s.corner = number("Startecke", s.corner, 1, 4)?;
        s.clockwise = number(
            "Richtung (1 im Uhrzeigersinn, 0 dagegen)",
            s.clockwise as usize,
            0,
            1,
        )? == 1;
        s.shift = number(
            "LEDs ab Ecke bis zum tatsächlichen Start",
            if s.shift < s.len() { s.shift } else { 0 },
            0,
            s.len() - 1,
        )?;
        s.level = number("Helligkeit in %", s.level as usize, 0, 100)? as u8;
        first += s.len();
    }
    println!("\n  Bildverarbeitung");
    c.profiles[c.active].fps = number(
        "Bilder pro Sekunde (10 bis 120)",
        c.profiles[c.active].fps as usize,
        10,
        120,
    )? as u32;
    c.profiles[c.active].depth = number(
        "Randtiefe in % (1 bis 30)",
        c.profiles[c.active].depth as usize,
        1,
        30,
    )? as u8;
    c.profiles[c.active].smooth = number(
        "Glättung in % (0 sofort, bis 95)",
        c.profiles[c.active].smooth as usize,
        0,
        95,
    )? as u8;
    c.profiles[c.active].cutoff = number(
        "Schwarzschwelle (0 bis 50)",
        c.profiles[c.active].cutoff as usize,
        0,
        50,
    )? as u8;
    c.remember_levels();
    c.validate()?;
    Ok(c)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let c = Settings {
            host: "wled.local".into(),
            strips: vec![
                Strip::default(),
                Strip {
                    screen: 2,
                    clockwise: false,
                    shift: 4,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert_eq!(
            Settings::parse(&serde_json::to_string(&c).unwrap()).unwrap(),
            c
        );
    }
    #[test]
    fn migration_and_json() {
        let dir = std::env::temp_dir().join(format!("randlicht-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("Randlicht.json");
        let ini = dir.join("Randlicht.ini");
        let old = "wled localhost\nausgang 1 35 0 34 20 2 0 0 80\nausgang 2 36 19 35 0 1 1 0 80";
        fs::write(&ini, old).unwrap();
        let mut c = Settings::load(&path).unwrap().unwrap();
        assert_eq!(c.strips[0].len(), 89);
        assert_eq!(c.strips[1].len(), 90);
        c.profiles[c.active].fps = 50;
        c.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap().unwrap(), c);
        assert_eq!(fs::read_to_string(&ini).unwrap(), old);
        fs::remove_file(ini).unwrap();
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn old_json_and_independent_profiles() {
        let mut c=Settings::parse(r#"{"host":"localhost","fps":50,"smooth":11,"cutoff":3,"depth":6,"strips":[{"screen":1,"edges":[35,0,34,20],"level":99,"corner":3,"clockwise":true,"shift":88}]}"#).unwrap();
        assert_eq!(c.profile().fps, 50);
        assert_eq!(c.profiles[2].levels[0], 99);
        c.active = 2;
        c.profiles[2].depth = 16;
        let mut d = Settings::parse(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(d.profile().depth, 16);
        assert_eq!(d.profiles[0].depth, 6);
        assert_eq!(d.strips[0].shift, 88);
        d.active = 4;
        assert!(d.validate().is_err());
    }
    #[test]
    fn reject_invalid() {
        for line in [
            "0 1 1 1 1 1 1 0 100",
            "1 0 0 0 0 1 0 0 0",
            "1 2 0 0 0 1 1 2 65",
            "1 2 0 0 0 5 1 0 65",
            "1 1 2 3 4 1 1 0 101",
        ] {
            assert!(Settings::parse(&format!("wled localhost\nausgang {line}")).is_err());
        }
    }
}
