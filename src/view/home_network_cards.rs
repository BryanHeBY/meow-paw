//! Home opt-in website latency check and exit IP information cards.
use super::*;
use meow_paw::unlock::{ExitIpInfo, SITE_TARGETS, SiteStatus, fetch_exit_ip, probe_site};
use std::sync::{Arc, Mutex};

struct SiteJobShared {
    updates: Vec<(usize, SiteStatus)>,
    finished: bool,
}

#[derive(Default)]
pub(super) struct HomeSiteTestState {
    pub(super) statuses: [SiteStatus; 4],
    running: bool,
    shared: Option<Arc<Mutex<SiteJobShared>>>,
}

impl HomeSiteTestState {
    pub(super) fn start(&mut self, port: u16, indices: Vec<usize>) {
        if indices.is_empty() {
            return;
        }
        for &idx in &indices {
            if let Some(slot) = self.statuses.get_mut(idx) {
                *slot = SiteStatus::Checking;
            }
        }
        let shared = Arc::new(Mutex::new(SiteJobShared {
            updates: Vec::new(),
            finished: false,
        }));
        self.running = true;
        self.shared = Some(Arc::clone(&shared));
        let _ = std::thread::Builder::new()
            .name("paw-site-test".into())
            .spawn(move || {
                for idx in indices {
                    if let Some(site) = SITE_TARGETS.get(idx) {
                        let status = probe_site(port, site.id);
                        if let Ok(mut guard) = shared.lock() {
                            guard.updates.push((idx, status));
                        }
                    }
                }
                if let Ok(mut guard) = shared.lock() {
                    guard.finished = true;
                }
            });
    }

    pub(super) fn poll(&mut self) -> bool {
        let Some(shared) = &self.shared else {
            return false;
        };
        let Ok(mut guard) = shared.lock() else {
            return false;
        };
        let mut changed = false;
        for (idx, status) in guard.updates.drain(..) {
            if let Some(slot) = self.statuses.get_mut(idx) {
                *slot = status;
                changed = true;
            }
        }
        let finished = guard.finished;
        drop(guard);
        if finished {
            self.shared = None;
            self.running = false;
            changed = true;
        }
        changed
    }
}

#[derive(Default)]
pub(super) enum HomeIpStatus {
    #[default]
    Idle,
    Checking,
    Ready(ExitIpInfo),
    Failed,
}

#[derive(Default)]
pub(super) struct HomeIpState {
    pub(super) status: HomeIpStatus,
    pub(super) reveal_ip: bool,
    shared: Option<Arc<Mutex<Option<Option<ExitIpInfo>>>>>,
}

impl HomeIpState {
    pub(super) fn was_ready(&self) -> bool {
        matches!(self.status, HomeIpStatus::Ready(_))
    }

    pub(super) fn reset(&mut self) {
        self.status = HomeIpStatus::Idle;
        self.shared = None;
    }

    pub(super) fn start(&mut self, port: u16) {
        self.status = HomeIpStatus::Checking;
        let shared = Arc::new(Mutex::new(None));
        self.shared = Some(Arc::clone(&shared));
        let _ = std::thread::Builder::new()
            .name("paw-exit-ip".into())
            .spawn(move || {
                let info = fetch_exit_ip(port);
                if let Ok(mut guard) = shared.lock() {
                    *guard = Some(info);
                }
            });
    }

    pub(super) fn poll(&mut self) -> bool {
        let Some(shared) = &self.shared else {
            return false;
        };
        let Ok(mut guard) = shared.lock() else {
            return false;
        };
        let Some(result) = guard.take() else {
            return false;
        };
        drop(guard);
        self.shared = None;
        self.status = match result {
            Some(info) => HomeIpStatus::Ready(info),
            None => HomeIpStatus::Failed,
        };
        true
    }
}

pub(super) fn mask_ip(ip: &str) -> String {
    if let Some((a, rest)) = ip.split_once('.')
        && let Some((b, _)) = rest.split_once('.')
    {
        return format!("{a}.{b}.*.*");
    }
    if ip.contains(':') {
        let prefix: String = ip.chars().take(9).collect();
        return format!("{prefix}::****");
    }
    "***".into()
}

impl Paw {
    pub(super) fn home_site_test_card(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let palette = self.content_palette();
        let (_, port) = self.state();
        let can_test = port.is_some() && !self.home_site_test.running;
        let test_all = themed_secondary_button(
            palette,
            "home-site-test-all",
            self.locale.message(Message::HomeSiteTestAll),
        )
        .disabled(!can_test)
        .on_click(cx.listener(|this, _, _, cx| {
            if let Some(port) = this.state().1 {
                this.home_site_test.start(port, vec![0, 1, 2, 3]);
                cx.notify();
            }
        }));

        let tiles = SITE_TARGETS.iter().enumerate().map(|(index, site)| {
            let status = self.home_site_test.statuses[index];
            let (label, color) = match status {
                SiteStatus::Idle => (
                    self.locale.message(Message::HomeSiteTestIdle).to_owned(),
                    palette.muted,
                ),
                SiteStatus::Checking => (
                    self.locale
                        .message(Message::UnlockStatusChecking)
                        .to_owned(),
                    palette.accent,
                ),
                SiteStatus::Reachable(ms) => {
                    let tone = if ms < 150 {
                        palette.good
                    } else if ms < 400 {
                        palette.up
                    } else {
                        palette.error
                    };
                    (format!("{ms} ms"), tone)
                }
                SiteStatus::TimedOut => (
                    self.locale.message(Message::UnlockTimedOut).to_owned(),
                    palette.error,
                ),
                SiteStatus::Failed => (
                    self.locale.message(Message::UnlockCheckFailed).to_owned(),
                    palette.error,
                ),
            };
            SemanticButton::new(("home-site-tile", index))
                .accessibility_label(format!("{}: {}", site.name, label))
                .disabled(!can_test)
                .min_w(px(110.))
                .flex_1()
                .rounded_md()
                .border_1()
                .border_color(rgb(palette.line))
                .bg(rgb(palette.canvas))
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .items_start()
                .gap_1()
                .focus_visible(move |s| s.border_2().border_color(rgb(palette.focus)))
                .when(can_test, |el| {
                    el.cursor_pointer()
                        .hover(move |s| s.bg(rgb(palette.hover)))
                        .on_click(cx.listener(move |this, event, _, cx| {
                            if matches!(event, ClickEvent::Keyboard(_)) {
                                cx.stop_propagation();
                            }
                            if let Some(port) = this.state().1 {
                                this.home_site_test.start(port, vec![index]);
                                cx.notify();
                            }
                        }))
                })
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(palette.text))
                        .child(site.name),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(color))
                        .child(label),
                )
        });

        home_dashboard::card_header(
            palette,
            "home-site-test-card",
            "icons/globe.svg",
            self.locale.message(Message::HomeSiteTest),
            Some(test_all.into_any_element()),
        )
        .child(
            div()
                .px_4()
                .pb_3()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().flex().flex_wrap().gap_2().children(tiles))
                .when(port.is_none(), |body| {
                    body.child(
                        div()
                            .text_xs()
                            .text_color(rgb(palette.muted))
                            .child(self.locale.message(Message::HomeIpNeedEngine)),
                    )
                }),
        )
    }

    pub(super) fn home_ip_info_card(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let palette = self.content_palette();
        let (_, port) = self.state();
        let checking = matches!(self.home_ip.status, HomeIpStatus::Checking);
        let can_detect = port.is_some() && !checking;

        let detect_btn = themed_secondary_button(
            palette,
            "home-ip-detect",
            if checking {
                self.locale.message(Message::HomeIpDetecting)
            } else {
                self.locale.message(Message::HomeIpDetect)
            },
        )
        .disabled(!can_detect)
        .on_click(cx.listener(|this, _, _, cx| {
            if let Some(port) = this.state().1 {
                this.home_ip.start(port);
                cx.notify();
            }
        }));

        let content = match &self.home_ip.status {
            HomeIpStatus::Idle => {
                div()
                    .text_xs()
                    .text_color(rgb(palette.muted))
                    .child(if port.is_some() {
                        self.locale.message(Message::HomeSiteTestIdle)
                    } else {
                        self.locale.message(Message::HomeIpNeedEngine)
                    })
            }
            HomeIpStatus::Checking => div()
                .text_xs()
                .text_color(rgb(palette.accent))
                .child(self.locale.message(Message::HomeIpDetecting)),
            HomeIpStatus::Failed => div()
                .text_xs()
                .text_color(rgb(palette.error))
                .child(self.locale.message(Message::HomeIpFailed)),
            HomeIpStatus::Ready(info) => {
                let shown_ip = if self.home_ip.reveal_ip {
                    info.ip.clone()
                } else {
                    mask_ip(&info.ip)
                };
                let ip_to_copy = info.ip.clone();
                let locale = self.locale;
                let region_code = if info.country_code.is_empty() {
                    String::new()
                } else {
                    meow_paw::unlock::format_region_with_flag(&info.country_code)
                };
                let location = [
                    region_code.as_str(),
                    info.country.as_str(),
                    info.city.as_str(),
                ]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
                let asn_org = [info.asn.as_str(), info.org.as_str()]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ");
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(palette.text))
                                    .child(shown_ip),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        themed_secondary_button(
                                            palette,
                                            "home-ip-copy",
                                            self.locale.message(Message::Copy),
                                        )
                                        .on_click(
                                            move |_, window, cx| {
                                                notice::copy(
                                                    ip_to_copy.clone(),
                                                    locale,
                                                    Message::HomeIpCopied,
                                                    window,
                                                    cx,
                                                );
                                            },
                                        ),
                                    )
                                    .child(
                                        themed_secondary_button(
                                            palette,
                                            "home-ip-reveal",
                                            if self.home_ip.reveal_ip {
                                                self.locale.message(Message::HomeIpHide)
                                            } else {
                                                self.locale.message(Message::HomeIpReveal)
                                            },
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.home_ip.reveal_ip = !this.home_ip.reveal_ip;
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .text_xs()
                            .child(
                                div()
                                    .text_color(rgb(palette.muted))
                                    .child(self.locale.message(Message::HomeIpLocation)),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(rgb(palette.text))
                                    .child(if location.is_empty() {
                                        "—".into()
                                    } else {
                                        location
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .text_xs()
                            .child(
                                div()
                                    .text_color(rgb(palette.muted))
                                    .child(self.locale.message(Message::HomeIpAsn)),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(rgb(palette.text))
                                    .child(if asn_org.is_empty() {
                                        "—".into()
                                    } else {
                                        asn_org
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(palette.muted))
                            .child(info.checked_at.clone()),
                    )
            }
        };

        home_dashboard::card_header(
            palette,
            "home-ip-info-card",
            "icons/radio-tower.svg",
            self.locale.message(Message::HomeIpInfo),
            Some(detect_btn.into_any_element()),
        )
        .child(div().px_4().pb_3().child(content))
    }
}

#[cfg(test)]
mod tests {
    use super::mask_ip;

    #[test]
    fn masks_ipv4_and_ipv6_addresses() {
        assert_eq!(mask_ip("203.0.113.42"), "203.0.*.*");
        assert!(mask_ip("2001:db8:85a3::8a2e").ends_with("::****"));
    }
}
