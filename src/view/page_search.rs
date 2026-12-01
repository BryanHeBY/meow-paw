//! Optional search modes for page filters. Literal search keeps
//! each page's existing Unicode folding semantics.
use super::*;
use gpui_kit::component::Sizable;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use regex::{Regex, RegexBuilder};
use std::cell::RefCell;

#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub(super) struct Options {
    case: bool,
    word: bool,
    regex: bool,
}

#[derive(Clone)]
pub(super) enum Pattern {
    Plain(String),
    Advanced(Regex),
    Invalid,
}

impl Pattern {
    pub(super) fn plain(query: &str) -> Self {
        Self::Plain(query.trim().to_lowercase())
    }

    pub(super) fn matches(&self, field: &str) -> bool {
        match self {
            Self::Plain(query) => query.is_empty() || field.to_lowercase().contains(query),
            Self::Advanced(regex) => regex.is_match(field),
            Self::Invalid => false,
        }
    }
}

impl Paw {
    pub(super) fn search_options(&self, page: Page) -> Options {
        self.page_search
            .get(&page)
            .map(|search| search.options)
            .unwrap_or_default()
    }

    pub(super) fn search_pattern(&self, page: Page, input: &SharedString) -> Pattern {
        self.page_search
            .get(&page)
            .map_or_else(|| Pattern::plain(input), |search| search.pattern(input))
    }
}

#[derive(Default)]
pub(super) struct Search {
    options: Options,
    cached: RefCell<Option<(Options, SharedString, Pattern)>>,
}

impl Search {
    pub(super) fn pattern(&self, input: &SharedString) -> Pattern {
        if self.options == Options::default() || input.trim().is_empty() {
            return Pattern::plain(input);
        }
        if let Some((options, text, pattern)) = self.cached.borrow().as_ref()
            && *options == self.options
            && text == input
        {
            return pattern.clone();
        }
        let text = input.trim();
        let mut expression = if self.options.regex {
            text.to_owned()
        } else {
            regex::escape(text)
        };
        if self.options.word {
            expression = format!(r"\b(?:{expression})\b");
        }
        let pattern = RegexBuilder::new(&expression)
            .case_insensitive(!self.options.case)
            .build()
            .map(Pattern::Advanced)
            .unwrap_or(Pattern::Invalid);
        *self.cached.borrow_mut() = Some((self.options, input.clone(), pattern.clone()));
        pattern
    }
}

pub(super) fn options_menu(paw: &Paw, page: Page, cx: &Context<Paw>) -> AnyElement {
    let locale = paw.locale;
    let localized = |en, zh| match locale {
        Locale::En => en,
        Locale::ZhCn => zh,
    };
    let title = localized("Search options", "搜索选项");
    let options = paw.search_options(page);
    let items = [
        (localized("Match case", "区分大小写"), options.case),
        (localized("Whole words", "全词匹配"), options.word),
        (localized("Regular expression", "正则表达式"), options.regex),
    ];
    let view = cx.weak_entity();
    Button::new("page-search-options")
        .accessibility_label(title)
        .tooltip(title)
        .small()
        .selected(options != Options::default())
        .child(line_icon(
            "icons/list-filter.svg",
            paw.content_palette().muted,
            15.,
        ))
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
            items
                .iter()
                .enumerate()
                .fold(menu, |menu, (index, (label, checked))| {
                    let view = view.clone();
                    menu.item(PopupMenuItem::new(*label).checked(*checked).on_click(
                        move |_, _, cx| {
                            let _ = view.update(cx, |paw, cx| {
                                if paw.page != page {
                                    return;
                                }
                                if page == Page::Rules {
                                    paw.rule_page = 0;
                                }
                                #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                                if page == Page::Connections {
                                    paw.connection_close_review = None;
                                }
                                let options = &mut paw.page_search.entry(page).or_default().options;
                                match index {
                                    0 => options.case = !options.case,
                                    1 => options.word = !options.word,
                                    _ => options.regex = !options.regex,
                                };
                                cx.notify();
                            });
                        },
                    ))
                })
        })
        .into_any_element()
}

pub(super) fn invalid_message(locale: Locale, palette: Palette) -> Div {
    div()
        .text_sm()
        .text_color(rgb(palette.error))
        .child(match locale {
            Locale::En => "Invalid regular expression",
            Locale::ZhCn => "正则表达式无效",
        })
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(super) fn log_highlights(
    regex: &Regex,
    entry: &meow_paw::engine::controller::LogEntry,
) -> [Vec<std::ops::Range<usize>>; 3] {
    let text = log_row_text(entry);
    let level_start = entry.time.len() + 1;
    let message_start = level_start + entry.level.len() + 1;
    let fields = [
        0..entry.time.len(),
        level_start..message_start - 1,
        message_start..text.len(),
    ];
    let mut parts: [Vec<_>; 3] = Default::default();
    for hit in regex
        .find_iter(&text)
        .filter(|hit| !hit.is_empty())
        .take(LOG_MATCH_HIGHLIGHT_LIMIT)
    {
        for (field, part) in fields.iter().zip(&mut parts) {
            let start = hit.start().max(field.start);
            let end = hit.end().min(field.end);
            if start < end {
                part.push(start - field.start..end - field.start);
            }
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::{Pattern, Search};
    use gpui_kit::SharedString;

    #[test]
    fn advanced_search_combines_flags_and_recovers_after_invalid_patterns() {
        let mut search = Search::default();
        search.options.regex = true;
        search.options.word = true;
        let query: SharedString = "alpha|beta".into();
        let Pattern::Advanced(re) = search.pattern(&query) else {
            panic!()
        };
        assert!(re.is_match("prefix ALPHA suffix"));
        assert!(!re.is_match("alphabets"));
        assert!(matches!(search.pattern(&"[".into()), Pattern::Invalid));
        search.options.case = true;
        let Pattern::Advanced(re) = search.pattern(&query) else {
            panic!()
        };
        assert!(!re.is_match("ALPHA"));
        assert!(re.is_match("beta"));
    }
}
