//! Advanced network settings (bypass, PAC generation, DNS overrides) and verifiable OS service/TUN inspection.
use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;

pub const DEFAULT_BYPASS_ENTRIES: &[&str] = &[
    "localhost",
    "127.0.0.1",
    "::1",
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "*.local",
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NetworkAdvancedPrefs {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bypass: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub proxy_guard: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pac_enabled: bool,
}

impl NetworkAdvancedPrefs {
    pub fn is_empty(&self) -> bool {
        self.bypass.is_empty() && !self.proxy_guard && !self.pac_enabled
    }

    pub fn effective_bypass(&self) -> Vec<String> {
        if self.bypass.is_empty() {
            DEFAULT_BYPASS_ENTRIES
                .iter()
                .map(|s| (*s).to_owned())
                .collect()
        } else {
            self.bypass.clone()
        }
    }
}

fn parse_ipv4_cidr(entry: &str) -> Option<(Ipv4Addr, Ipv4Addr)> {
    let (addr_str, prefix_str) = entry.split_once('/')?;
    let addr: Ipv4Addr = addr_str.parse().ok()?;
    let prefix: u32 = prefix_str.parse().ok()?;
    if prefix > 32 {
        return None;
    }
    let mask_bits = if prefix == 0 {
        0u32
    } else {
        !0u32 << (32 - prefix)
    };
    let mask = Ipv4Addr::from(mask_bits);
    let net = Ipv4Addr::from(u32::from(addr) & mask_bits);
    Some((net, mask))
}

pub fn generate_pac_script(port: u16, bypass: &[String]) -> String {
    let checks: Vec<String> = bypass
        .iter()
        .map(|raw| raw.trim())
        .filter(|entry| !entry.is_empty() && !entry.chars().any(char::is_control))
        .map(|entry| {
            if let Some((net, mask)) = parse_ipv4_cidr(entry) {
                format!("    if (isInNet(host, \"{net}\", \"{mask}\")) return \"DIRECT\";")
            } else if entry.parse::<std::net::Ipv6Addr>().is_ok() {
                format!("    if (host === \"{entry}\") return \"DIRECT\";")
            } else {
                let escaped = entry.replace('\\', "\\\\").replace('"', "\\\"");
                format!("    if (shExpMatch(host, \"{escaped}\")) return \"DIRECT\";")
            }
        })
        .collect();
    let bypass_block = checks.join("\n");
    format!(
        "function FindProxyForURL(url, host) {{\n    if (isPlainHostName(host)) return \"DIRECT\";\n{bypass_block}\n    return \"PROXY {}:{port}; DIRECT\";\n}}\n",
        Ipv4Addr::LOCALHOST
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceState {
    Running,
    Installed,
    NotInstalled,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceInspection {
    pub state: ServiceState,
    pub tun_capable: bool,
    pub detail: String,
    pub platform_note: &'static str,
}

fn sanitize_systemd_exec(engine_path: &str) -> String {
    let clean: String = engine_path.chars().filter(|c| !c.is_control()).collect();
    if clean.contains([' ', '\t', '"', '\\', '$', '%']) {
        let escaped = clean.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\"")
    } else {
        clean
    }
}

pub fn linux_systemd_unit(engine_path: &str) -> String {
    let exec = sanitize_systemd_exec(engine_path);
    format!(
        "[Unit]\nDescription=Meow Paw Privileged Core Service\nAfter=network-online.target\nWants=network-online.target\n\n[Service]\nType=simple\nExecStart={exec}\nRestart=on-failure\nRestartSec=3\nAmbientCapabilities=CAP_NET_ADMIN CAP_NET_BIND_SERVICE\nCapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_BIND_SERVICE\nNoNewPrivileges=true\n\n[Install]\nWantedBy=multi-user.target\n"
    )
}

pub fn platform_service_template(engine_path: &str) -> String {
    #[cfg(target_os = "macos")]
    {
        let escaped = engine_path
            .chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>Label</key>\n  <string>io.meow.paw.helper</string>\n  <key>ProgramArguments</key>\n  <array>\n    <string>{escaped}</string>\n  </array>\n  <key>RunAtLoad</key>\n  <true/>\n</dict>\n</plist>\n"
        )
    }
    #[cfg(windows)]
    {
        let clean: String = engine_path.chars().filter(|c| !c.is_control()).collect();
        let escaped = clean.replace('"', "\\\"");
        format!(
            "sc.exe create MeowPawService binPath= \"\\\"{escaped}\\\"\" start= auto\nsc.exe start MeowPawService\n"
        )
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        linux_systemd_unit(engine_path)
    }
}

pub fn inspect_privileged_service() -> ServiceInspection {
    #[cfg(target_os = "linux")]
    {
        let tun_device = std::path::Path::new("/dev/net/tun").exists();
        let unit_exists = std::path::Path::new("/etc/systemd/system/meow-paw-service.service")
            .exists()
            || std::path::Path::new("/usr/lib/systemd/system/meow-paw-service.service").exists();
        let active = std::process::Command::new("systemctl")
            .args(["is-active", "--quiet", "meow-paw-service"])
            .status()
            .is_ok_and(|s| s.success());
        let state = if active {
            ServiceState::Running
        } else if unit_exists {
            ServiceState::Installed
        } else {
            ServiceState::NotInstalled
        };
        let detail = format!(
            "/dev/net/tun: {} · systemd unit: {}",
            if tun_device { "present" } else { "missing" },
            if active {
                "active"
            } else if unit_exists {
                "installed (inactive)"
            } else {
                "not installed"
            }
        );
        ServiceInspection {
            state,
            tun_capable: tun_device && active,
            detail,
            platform_note: "Linux baseline supports systemd privileged service with CAP_NET_ADMIN for TUN.",
        }
    }
    #[cfg(target_os = "macos")]
    {
        let plist = std::path::Path::new("/Library/LaunchDaemons/io.meow.paw.helper.plist");
        let installed = plist.exists();
        ServiceInspection {
            state: if installed {
                ServiceState::Installed
            } else {
                ServiceState::NotInstalled
            },
            tun_capable: installed,
            detail: if installed {
                "LaunchDaemon plist present".into()
            } else {
                "Privileged helper LaunchDaemon not installed".into()
            },
            platform_note: "macOS privileged helper requires a signed LaunchDaemon for utun lifecycle.",
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let query = std::process::Command::new("sc")
            .args(["query", "MeowPawService"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let (state, detail) = match query {
            Ok(out) if out.status.success() => {
                let text = String::from_utf8_lossy(&out.stdout);
                if text.contains("RUNNING") {
                    (ServiceState::Running, "MeowPawService is RUNNING".into())
                } else {
                    (
                        ServiceState::Installed,
                        "MeowPawService is installed (stopped)".into(),
                    )
                }
            }
            _ => (
                ServiceState::NotInstalled,
                "MeowPawService is not installed".into(),
            ),
        };
        ServiceInspection {
            state,
            tun_capable: state == ServiceState::Running,
            detail,
            platform_note: "Windows privileged TUN requires installing the elevated Windows Service (WinTUN).",
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        ServiceInspection {
            state: ServiceState::Unsupported,
            tun_capable: false,
            detail: "Unsupported platform".into(),
            platform_note: "Privileged service inspection is unavailable on this OS.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_loopback_pac_with_bypass_entries() {
        let pac = generate_pac_script(
            7890,
            &[
                "localhost".into(),
                "10.*".into(),
                "192.168.0.0/16".into(),
                "::1".into(),
            ],
        );
        assert!(pac.contains("FindProxyForURL"));
        assert!(pac.contains("PROXY 127.0.0.1:7890; DIRECT"));
        assert!(pac.contains("shExpMatch(host, \"localhost\")"));
        assert!(pac.contains("shExpMatch(host, \"10.*\")"));
        assert!(pac.contains("isInNet(host, \"192.168.0.0\", \"255.255.0.0\")"));
        assert!(pac.contains("host === \"::1\""));
    }

    #[test]
    fn systemd_unit_enforces_minimal_capabilities() {
        let unit = linux_systemd_unit("/usr/local/bin/meow");
        assert!(unit.contains("CAP_NET_ADMIN"));
        assert!(unit.contains("NoNewPrivileges=true"));
        assert!(unit.contains("ExecStart=/usr/local/bin/meow"));
    }
}
