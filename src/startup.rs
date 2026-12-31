use super::Result;

#[cfg(windows)]
mod os {
    use super::*;
    use windows::{core::w, Win32::System::Registry::*};
    const KEY: windows::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const NAME: windows::core::PCWSTR = w!("Randlicht");
    fn command() -> Result<String> {
        let exe = std::env::current_exe()?;
        let path = exe.to_str().ok_or("Ungültiger Programmpfad")?;
        let cmd = format!("\"{}\" --autostart", path.trim_start_matches(r"\\?\"));
        if cmd.encode_utf16().count() >= 260 {
            return Err("Bitte einen kürzeren Pfad für den Autostart verwenden.".into());
        }
        Ok(cmd)
    }
    fn value() -> Result<Option<String>> {
        let mut buf = [0u16; 512];
        let mut len = (buf.len() * 2) as u32;
        let err = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                KEY,
                NAME,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut len),
            )
        };
        if err.0 == 2 {
            return Ok(None);
        }
        err.ok()?;
        Ok(Some(
            String::from_utf16_lossy(&buf[..len as usize / 2])
                .trim_end_matches('\0')
                .to_string(),
        ))
    }
    pub fn enabled() -> Result<bool> {
        Ok(value()?.as_ref() == Some(&command()?))
    }
    pub fn set(on: bool) -> Result<()> {
        if enabled()? == on {
            return Ok(());
        }
        if on {
            if let Some(old) = value()? {
                if !old.ends_with("Randlicht.exe\" --autostart") {
                    return Err("Der Autostart-Name Randlicht ist bereits vergeben.".into());
                }
            }
            let data: Vec<u16> = command()?.encode_utf16().chain([0]).collect();
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    KEY,
                    NAME,
                    REG_SZ.0,
                    Some(data.as_ptr().cast()),
                    (data.len() * 2) as u32,
                )
                .ok()?;
            }
        } else {
            unsafe {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, NAME).ok()?;
            }
        }
        if enabled()? != on {
            return Err("Autostart konnte nicht bestätigt werden.".into());
        }
        Ok(())
    }
}
#[cfg(target_os = "macos")]
mod os {
    use super::*;
    use std::{fs, path::PathBuf};
    fn path() -> Result<PathBuf> {
        Ok(
            PathBuf::from(std::env::var_os("HOME").ok_or("Benutzerordner fehlt")?)
                .join("Library/LaunchAgents/local.randlicht.plist"),
        )
    }
    fn plist() -> Result<String> {
        let exe = std::env::current_exe()?
            .to_string_lossy()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        Ok(format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>local.randlicht</string>
<key>ProgramArguments</key><array><string>{exe}</string><string>--autostart</string></array>
<key>LimitLoadToSessionType</key><string>Aqua</string>
<key>RunAtLoad</key><true/>
</dict></plist>"#
        ))
    }
    pub fn enabled() -> Result<bool> {
        let p = path()?;
        Ok(p.try_exists()? && fs::read_to_string(p)? == plist()?)
    }
    pub fn set(on: bool) -> Result<()> {
        if enabled()? == on {
            return Ok(());
        }
        let p = path()?;
        if on {
            fs::create_dir_all(p.parent().unwrap())?;
            if p.try_exists()?
                && !fs::read_to_string(&p)?.contains("<string>local.randlicht</string>")
            {
                return Err("Startdatei bereits belegt".into());
            }
            fs::write(p, plist()?)?;
        } else {
            fs::remove_file(p)?;
        }
        Ok(())
    }
}
pub use os::{enabled, set};
