//! Settings search matches individual controls and records their layout anchors.
use gpui_kit::{ScrollAnchor, ScrollHandle};
use meow_paw::i18n::{Locale, Message};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SettingSection {
    System,
    Engine,
    Basic,
    Advanced,
}

impl SettingSection {
    pub(super) fn title(self) -> Message {
        match self {
            Self::System => Message::System,
            Self::Engine => Message::MeowEngine,
            Self::Basic => Message::SettingsBasic,
            Self::Advanced => Message::SettingsAdvanced,
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum SettingTarget {
    TunMode,
    SystemProxy,
    LocalListener,
    CopyProxyEnv,
    NetworkAdvanced,
    Dns,
    EngineSession,
    EngineExecutable,
    MixedProxyPort,
    OpenConfigDir,
    Language,
    Theme,
    ReduceMotion,
    DefaultStartPage,
    DefaultProbe,
    DefaultProbeTimeout,
    SidebarLayout,
    BackupAndRestore,
    Autostart,
    SilentStart,
    LightweightMode,
    LogFiles,
    TrayBehavior,
    ApplicationVersion,
    QuitApplication,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SettingMatch {
    pub(super) target: SettingTarget,
    pub(super) section: SettingSection,
    pub(super) label: Message,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Visibility {
    pub(super) system: bool,
    pub(super) engine: bool,
    pub(super) basic: bool,
    pub(super) advanced: bool,
}

struct CatalogEntry {
    target: SettingTarget,
    section: SettingSection,
    label: Message,
    messages: &'static [Message],
    aliases: &'static str,
}

const CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        target: SettingTarget::TunMode,
        section: SettingSection::System,
        label: Message::TunMode,
        messages: &[Message::System, Message::TunMode, Message::TunDescription],
        aliases: "tun virtual adapter network 虚拟网卡 网络",
    },
    #[cfg(any(
        target_os = "linux",
        windows,
        all(target_os = "macos", feature = "macos-proxy-preview")
    ))]
    CatalogEntry {
        target: SettingTarget::SystemProxy,
        section: SettingSection::System,
        label: Message::SystemProxy,
        messages: &[Message::System, Message::SystemProxy],
        aliases: "system proxy desktop http https 系统代理 代理",
    },
    CatalogEntry {
        target: SettingTarget::LocalListener,
        section: SettingSection::System,
        label: Message::LocalListener,
        messages: &[
            Message::System,
            Message::LocalListener,
            Message::ListenerDescription,
        ],
        aliases: "listener loopback localhost 127.0.0.1 本地监听 回环",
    },
    CatalogEntry {
        target: SettingTarget::CopyProxyEnv,
        section: SettingSection::System,
        label: Message::CopyProxyEnv,
        messages: &[
            Message::System,
            Message::CopyProxyEnv,
            Message::CopyProxyEnvDescription,
        ],
        aliases: "env export http_proxy https_proxy all_proxy shell terminal bash fish nushell cmd powershell 环境变量 终端 命令 复制",
    },
    CatalogEntry {
        target: SettingTarget::NetworkAdvanced,
        section: SettingSection::System,
        label: Message::NetAdvTitle,
        messages: &[
            Message::System,
            Message::NetAdvTitle,
            Message::NetAdvDescription,
            Message::NetAdvTabBypassPac,
            Message::NetAdvTabServiceTun,
        ],
        aliases: "pac bypass guard ipv6 lan service tun systemd configs 绕过 局域网 特权服务 守护",
    },
    CatalogEntry {
        target: SettingTarget::Dns,
        section: SettingSection::System,
        label: Message::SettingsDns,
        messages: &[Message::SettingsDns],
        aliases: "dns resolver nameserver fake-ip 域名解析",
    },
    CatalogEntry {
        target: SettingTarget::EngineSession,
        section: SettingSection::Engine,
        label: Message::EngineSession,
        messages: &[Message::MeowEngine, Message::EngineSession],
        aliases: "core engine session status 内核 状态 会话",
    },
    CatalogEntry {
        target: SettingTarget::EngineExecutable,
        section: SettingSection::Engine,
        label: Message::MeowExecutable,
        messages: &[Message::MeowEngine, Message::MeowExecutable],
        aliases: "core engine executable binary path browse 内核 可执行 路径 引擎",
    },
    CatalogEntry {
        target: SettingTarget::MixedProxyPort,
        section: SettingSection::Engine,
        label: Message::MixedProxyPort,
        messages: &[
            Message::MeowEngine,
            Message::MixedProxyPort,
            Message::MixedProxyPortHelp,
        ],
        aliases: "core engine port mixed socks http 7890 端口 混合端口",
    },
    CatalogEntry {
        target: SettingTarget::OpenConfigDir,
        section: SettingSection::Engine,
        label: Message::OpenConfigDir,
        messages: &[
            Message::MeowEngine,
            Message::OpenConfigDir,
            Message::OpenConfigDirDescription,
        ],
        aliases: "config directory folder path open explorer finder 配置目录 文件夹 目录",
    },
    CatalogEntry {
        target: SettingTarget::Language,
        section: SettingSection::Basic,
        label: Message::Language,
        messages: &[
            Message::SettingsBasic,
            Message::Language,
            Message::CurrentLanguage,
            Message::SavedLanguage,
        ],
        aliases: "locale language english chinese 中文 语言 简体中文 英文",
    },
    CatalogEntry {
        target: SettingTarget::Theme,
        section: SettingSection::Basic,
        label: Message::Theme,
        messages: &[
            Message::SettingsBasic,
            Message::Theme,
            Message::ThemeLight,
            Message::ThemeDark,
        ],
        aliases: "theme appearance dark light color 主题 外观 浅色 深色 暗色",
    },
    CatalogEntry {
        target: SettingTarget::ReduceMotion,
        section: SettingSection::Basic,
        label: Message::ReduceMotion,
        messages: &[
            Message::SettingsBasic,
            Message::ReduceMotion,
            Message::ReduceMotionDescription,
        ],
        aliases: "motion animation reduce 动画 减弱动态效果",
    },
    CatalogEntry {
        target: SettingTarget::DefaultStartPage,
        section: SettingSection::Basic,
        label: Message::DefaultStartPage,
        messages: &[
            Message::SettingsBasic,
            Message::DefaultStartPage,
            Message::DefaultStartPageDescription,
        ],
        aliases: "start page launch default home proxies startup 启动页 默认页面 首页",
    },
    CatalogEntry {
        target: SettingTarget::DefaultProbe,
        section: SettingSection::Basic,
        label: Message::DefaultProbeUrl,
        messages: &[Message::SettingsBasic, Message::DefaultProbeUrl],
        aliases: "probe latency test url ping 204 测速 延迟",
    },
    CatalogEntry {
        target: SettingTarget::DefaultProbeTimeout,
        section: SettingSection::Basic,
        label: Message::DefaultProbeTimeout,
        messages: &[Message::DefaultProbeTimeout],
        aliases: "probe latency test timeout 超时",
    },
    CatalogEntry {
        target: SettingTarget::SidebarLayout,
        section: SettingSection::Basic,
        label: Message::SidebarLayout,
        messages: &[
            Message::SettingsBasic,
            Message::SidebarLayout,
            Message::SidebarLayoutDescription,
        ],
        aliases: "sidebar layout collapse compact navigation rail 侧栏 导航 折叠 布局",
    },
    CatalogEntry {
        target: SettingTarget::BackupAndRestore,
        section: SettingSection::Advanced,
        label: Message::BackupAndRestore,
        messages: &[
            Message::SettingsAdvanced,
            Message::BackupAndRestore,
            Message::BackupAndRestoreDescription,
        ],
        aliases: "backup restore export import webdav snapshot 备份 恢复 导出 导入 同步",
    },
    CatalogEntry {
        target: SettingTarget::Autostart,
        section: SettingSection::Advanced,
        label: Message::LifecycleAutostart,
        messages: &[
            Message::SettingsAdvanced,
            Message::LifecycleAutostart,
            Message::LifecycleAutostartDescription,
        ],
        aliases: "autostart login boot startup 开机自启 自启 启动",
    },
    CatalogEntry {
        target: SettingTarget::SilentStart,
        section: SettingSection::Advanced,
        label: Message::LifecycleSilentStart,
        messages: &[
            Message::SettingsAdvanced,
            Message::LifecycleSilentStart,
            Message::LifecycleSilentStartDescription,
        ],
        aliases: "silent minimize background start 静默启动 后台启动",
    },
    CatalogEntry {
        target: SettingTarget::LightweightMode,
        section: SettingSection::Advanced,
        label: Message::LifecycleLightweightMode,
        messages: &[
            Message::SettingsAdvanced,
            Message::LifecycleLightweightMode,
            Message::LifecycleLightweightModeDescription,
        ],
        aliases: "lightweight memory low ram 轻量模式 省内存",
    },
    CatalogEntry {
        target: SettingTarget::LogFiles,
        section: SettingSection::Advanced,
        label: Message::LifecycleLogFiles,
        messages: &[
            Message::SettingsAdvanced,
            Message::LifecycleLogFiles,
            Message::LifecycleExportLogs,
            Message::LifecycleClearLogs,
        ],
        aliases: "log file export clear diagnostic 日志 文件 导出 清理",
    },
    CatalogEntry {
        target: SettingTarget::TrayBehavior,
        section: SettingSection::Advanced,
        label: Message::TrayBehavior,
        messages: &[Message::SettingsAdvanced, Message::TrayBehavior],
        aliases: "tray menu bar status icon close background 托盘 菜单栏 后台",
    },
    CatalogEntry {
        target: SettingTarget::ApplicationVersion,
        section: SettingSection::Advanced,
        label: Message::ApplicationVersion,
        messages: &[Message::SettingsAdvanced, Message::ApplicationVersion],
        aliases: "app application version about build 程序 版本 关于",
    },
    CatalogEntry {
        target: SettingTarget::QuitApplication,
        section: SettingSection::Advanced,
        label: Message::QuitApplication,
        messages: &[
            Message::SettingsAdvanced,
            Message::QuitApplication,
            Message::QuitDescription,
        ],
        aliases: "quit exit close app 退出 关闭",
    },
];

pub(super) fn anchors(scroll: &ScrollHandle) -> HashMap<SettingTarget, ScrollAnchor> {
    CATALOG
        .iter()
        .map(|entry| (entry.target, ScrollAnchor::for_handle(scroll.clone())))
        .collect()
}

fn entry_matches(locale: Locale, entry: &CatalogEntry, words: &[&str]) -> bool {
    let mut terms = entry.aliases.to_owned();
    for &message in entry.messages {
        terms.push(' ');
        terms.push_str(&locale.message(message).to_lowercase());
    }
    words.iter().all(|word| terms.contains(word))
}

pub(super) fn search_items(locale: Locale, query: &str) -> Vec<SettingMatch> {
    let normalized = query.trim().to_lowercase();
    if normalized.is_empty() {
        return Vec::new();
    }
    let words: Vec<&str> = normalized.split_whitespace().collect();
    CATALOG
        .iter()
        .filter(|entry| entry_matches(locale, entry, &words))
        .map(|entry| SettingMatch {
            target: entry.target,
            section: entry.section,
            label: entry.label,
        })
        .collect()
}

impl Visibility {
    pub(super) fn from_query(locale: Locale, query: &str) -> Self {
        let normalized = query.trim().to_lowercase();
        if normalized.is_empty() {
            return Self {
                system: true,
                engine: true,
                basic: true,
                advanced: true,
            };
        }
        let matches = search_items(locale, &normalized);
        Self {
            system: matches.iter().any(|m| m.section == SettingSection::System),
            engine: matches.iter().any(|m| m.section == SettingSection::Engine),
            basic: matches.iter().any(|m| m.section == SettingSection::Basic),
            advanced: matches
                .iter()
                .any(|m| m.section == SettingSection::Advanced),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_case_and_whitespace_and_keeps_section_context() {
        assert_eq!(
            Visibility::from_query(Locale::En, " \tCORE  port "),
            Visibility {
                system: false,
                engine: true,
                basic: false,
                advanced: false,
            }
        );
        assert_eq!(
            Visibility::from_query(Locale::ZhCn, "粘贴香蕉"),
            Visibility {
                system: false,
                engine: false,
                basic: false,
                advanced: false,
            }
        );
    }

    #[test]
    fn blank_input_resets_and_aliases_work_across_languages() {
        assert_eq!(
            Visibility::from_query(Locale::En, "   "),
            Visibility {
                system: true,
                engine: true,
                basic: true,
                advanced: true,
            }
        );
        assert!(Visibility::from_query(Locale::En, "虚拟网卡").system);
        assert!(Visibility::from_query(Locale::ZhCn, "locale").basic);
        assert!(Visibility::from_query(Locale::En, "quit").advanced);
    }

    #[test]
    fn dns_and_timeout_have_their_own_targets() {
        for (query, expected) in [
            ("DNS", SettingTarget::Dns),
            ("timeout", SettingTarget::DefaultProbeTimeout),
        ] {
            let hits = search_items(Locale::En, query);
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].target, expected);
        }
    }

    #[test]
    fn item_search_resolves_port_and_language_directly() {
        let port_hits = search_items(Locale::ZhCn, "端口");
        assert!(
            port_hits
                .iter()
                .any(|hit| hit.target == SettingTarget::MixedProxyPort)
        );
        let env_hits = search_items(Locale::En, "http_proxy");
        assert_eq!(env_hits.len(), 1);
        assert_eq!(env_hits[0].target, SettingTarget::CopyProxyEnv);
        let start_hits = search_items(Locale::ZhCn, "启动页");
        assert_eq!(start_hits.len(), 1);
        assert_eq!(start_hits[0].target, SettingTarget::DefaultStartPage);
    }
}
