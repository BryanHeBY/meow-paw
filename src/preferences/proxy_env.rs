use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ProxyShell {
    Bash,
    Fish,
    Nushell,
    Cmd,
    PowerShell,
}

impl Default for ProxyShell {
    fn default() -> Self {
        if cfg!(windows) { Self::Cmd } else { Self::Bash }
    }
}

impl ProxyShell {
    pub(crate) const ALL: [Self; 5] = [
        Self::Bash,
        Self::Fish,
        Self::Nushell,
        Self::Cmd,
        Self::PowerShell,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Bash => "Bash",
            Self::Fish => "Fish",
            Self::Nushell => "Nushell",
            Self::Cmd => "CMD",
            Self::PowerShell => "PowerShell",
        }
    }

    pub(crate) fn command(self, port: u16) -> String {
        let http = format!("http://127.0.0.1:{port}");
        let socks = format!("socks5://127.0.0.1:{port}");
        match self {
            Self::Bash => format!("export http_proxy={http} https_proxy={http} all_proxy={socks}"),
            Self::Fish => format!(
                "set -gx http_proxy {http}; set -gx https_proxy {http}; set -gx all_proxy {socks}"
            ),
            Self::Nushell => format!(
                "load-env {{ http_proxy: '{http}', https_proxy: '{http}', all_proxy: '{socks}' }}"
            ),
            Self::Cmd => format!(
                "set \"http_proxy={http}\" && set \"https_proxy={http}\" && set \"all_proxy={socks}\""
            ),
            Self::PowerShell => format!(
                "$env:http_proxy = '{http}'; $env:https_proxy = '{http}'; $env:all_proxy = '{socks}'"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_syntax_and_port_match_each_shell() {
        let port = 17891;
        let http = "http://127.0.0.1:17891";
        let socks = "socks5://127.0.0.1:17891";
        for (shell, expected) in [
            (
                ProxyShell::Bash,
                format!("export http_proxy={http} https_proxy={http} all_proxy={socks}"),
            ),
            (
                ProxyShell::Fish,
                format!(
                    "set -gx http_proxy {http}; set -gx https_proxy {http}; set -gx all_proxy {socks}"
                ),
            ),
            (
                ProxyShell::Nushell,
                format!(
                    "load-env {{ http_proxy: '{http}', https_proxy: '{http}', all_proxy: '{socks}' }}"
                ),
            ),
            (
                ProxyShell::Cmd,
                format!(
                    "set \"http_proxy={http}\" && set \"https_proxy={http}\" && set \"all_proxy={socks}\""
                ),
            ),
            (
                ProxyShell::PowerShell,
                format!(
                    "$env:http_proxy = '{http}'; $env:https_proxy = '{http}'; $env:all_proxy = '{socks}'"
                ),
            ),
        ] {
            assert_eq!(shell.command(port), expected);
        }
    }

    #[test]
    fn shell_selection_survives_reopening_legacy_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("selections.json");
        std::fs::write(&path, r#"{"default_start_page":"profiles"}"#).unwrap();
        let mut prefs = super::super::Preferences::open(path.clone()).unwrap();
        assert_eq!(prefs.proxy_shell(), ProxyShell::default());
        for shell in ProxyShell::ALL {
            prefs.set_proxy_shell(shell).unwrap();
            let reopened = super::super::Preferences::open(path.clone()).unwrap();
            assert_eq!(reopened.proxy_shell(), shell);
            assert_eq!(reopened.default_start_page(), Some("profiles"));
        }
    }
}
