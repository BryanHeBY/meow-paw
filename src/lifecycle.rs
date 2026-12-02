//! Cross-platform launch-at-login integration (Linux XDG autostart, macOS LaunchAgent, Windows HKCU Run).
use std::io;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(target_os = "linux")]
pub fn autostart_entry_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("autostart").join("meow-paw.desktop"))
}

#[cfg(target_os = "macos")]
pub fn autostart_entry_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    Some(
        home.join("Library")
            .join("LaunchAgents")
            .join("io.meow.paw.plist"),
    )
}

#[cfg(target_os = "linux")]
fn render_linux_desktop(exe: &Path, silent: bool) -> String {
    let raw = exe.display().to_string();
    let mut escaped = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\n' | '\r' => {}
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '`' => escaped.push_str("\\`"),
            '$' => escaped.push_str("\\$"),
            '%' => escaped.push_str("%%"),
            _ => escaped.push(ch),
        }
    }
    let flag = if silent { " --silent" } else { "" };
    format!(
        "[Desktop Entry]\nType=Application\nName=Meow Paw\nExec=\"{escaped}\"{flag}\nX-GNOME-Autostart-enabled=true\n"
    )
}

#[cfg(target_os = "macos")]
fn render_macos_plist(exe: &Path, silent: bool) -> String {
    let escaped = exe
        .display()
        .to_string()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let silent_arg = if silent {
        "\n    <string>--silent</string>"
    } else {
        ""
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>Label</key>\n  <string>io.meow.paw</string>\n  <key>ProgramArguments</key>\n  <array>\n    <string>{escaped}</string>{silent_arg}\n  </array>\n  <key>RunAtLoad</key>\n  <true/>\n</dict>\n</plist>\n"
    )
}

pub fn set_autostart(enabled: bool, silent: bool) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        let path = autostart_entry_path()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No autostart directory"))?;
        if enabled {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let exe = std::env::current_exe()?;
            fs::write(path, render_linux_desktop(&exe, silent))?;
        } else if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let path = autostart_entry_path()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No LaunchAgents directory"))?;
        if enabled {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let exe = std::env::current_exe()?;
            fs::write(path, render_macos_plist(&exe, silent))?;
        } else if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if enabled {
            let exe = std::env::current_exe()?;
            let flag = if silent { " --silent" } else { "" };
            let value = format!("\"{}\"{flag}", exe.display());
            let status = std::process::Command::new("reg")
                .args([
                    "add", key, "/v", "MeowPaw", "/t", "REG_SZ", "/d", &value, "/f",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status()?;
            if !status.success() {
                return Err(io::Error::other("Failed to write Run registry value"));
            }
        } else {
            let _ = std::process::Command::new("reg")
                .args(["delete", key, "/v", "MeowPaw", "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (enabled, silent);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Autostart is not supported on this platform",
        ))
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_desktop_entry_includes_silent_flag_when_requested() {
        let entry = super::render_linux_desktop(std::path::Path::new("/usr/bin/meow-paw"), true);
        assert!(entry.contains("Exec=\"/usr/bin/meow-paw\" --silent"));
        assert!(entry.contains("X-GNOME-Autostart-enabled=true"));
        let escaped =
            super::render_linux_desktop(std::path::Path::new("/opt/a$b`c\"d\\e%f/meow-paw"), false);
        assert!(escaped.contains("Exec=\"/opt/a\\$b\\`c\\\"d\\\\e%%f/meow-paw\"\n"));
    }
}
