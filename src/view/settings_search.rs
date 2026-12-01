//! Settings search filters whole sections so an action never loses its context.
use meow_paw::i18n::{Locale, Message};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Visibility {
    pub(super) system: bool,
    pub(super) engine: bool,
    pub(super) language: bool,
    pub(super) app: bool,
}

impl Visibility {
    pub(super) fn from_query(locale: Locale, query: &str) -> Self {
        let query = query.to_lowercase();
        let matches = |messages: &[Message], aliases: &str| {
            let mut terms = aliases.to_owned();
            for &message in messages {
                terms.push(' ');
                terms.push_str(&locale.message(message).to_lowercase());
            }
            query.split_whitespace().all(|word| terms.contains(word))
        };
        Self {
            system: matches(
                &[
                    Message::System,
                    Message::SystemProxy,
                    Message::LocalListener,
                    Message::TunMode,
                ],
                "tun virtual adapter proxy network 系统代理 虚拟网卡 网络",
            ),
            engine: matches(
                &[
                    Message::MeowEngine,
                    Message::EngineSession,
                    Message::MeowExecutable,
                    Message::MixedProxyPort,
                ],
                "core engine executable port binary 内核 端口 引擎",
            ),
            language: matches(
                &[Message::Language, Message::CurrentLanguage],
                "locale english chinese 中文 语言 简体中文",
            ),
            app: matches(
                &[
                    Message::ApplicationVersion,
                    Message::QuitApplication,
                    Message::TrayBehavior,
                    Message::Theme,
                    Message::ThemeLight,
                    Message::ThemeDark,
                    Message::ReduceMotion,
                ],
                "app application version quit tray menu bar animation theme appearance 程序 版本 退出 托盘 菜单栏 动画",
            ),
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
                language: false,
                app: false,
            }
        );
        assert_eq!(
            Visibility::from_query(Locale::ZhCn, "粘贴香蕉"),
            Visibility {
                system: false,
                engine: false,
                language: false,
                app: false,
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
                language: true,
                app: true,
            }
        );
        assert!(Visibility::from_query(Locale::En, "虚拟网卡").system);
        assert!(Visibility::from_query(Locale::ZhCn, "locale").language);
    }
}
