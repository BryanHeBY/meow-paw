//! Home opt-in website latency check and exit IP information cards.
use super::*;
use crate::preferences::HomeSite;
use meow_paw::unlock::{ExitIpInfo, SiteStatus, fetch_exit_ip};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};

#[derive(Default)]
pub(super) struct HomeSiteTestState {
    statuses: HashMap<String, SiteStatus>,
    results: Option<mpsc::Receiver<(String, SiteStatus)>>,
}

impl HomeSiteTestState {
    fn start(&mut self, port: u16, sites: Vec<HomeSite>) {
        self.start_with(sites, move |url| {
            meow_paw::unlock::media::probe_site_url(port, url)
        });
    }

    fn start_with(
        &mut self,
        sites: Vec<HomeSite>,
        probe: impl Fn(&str) -> SiteStatus + Send + Sync + 'static,
    ) {
        if sites.is_empty() || self.results.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let count = sites.len().min(4);
        for site in &sites {
            self.statuses.insert(site.url.clone(), SiteStatus::Checking);
        }
        let jobs = Arc::new((sites, AtomicUsize::new(0), probe));
        for _ in 0..count {
            let jobs = jobs.clone();
            let tx = tx.clone();
            let _ = std::thread::Builder::new()
                .name("paw-site-test".into())
                .spawn(move || {
                    while let Some(site) = jobs.0.get(jobs.1.fetch_add(1, Ordering::Relaxed)) {
                        let status = jobs.2(&site.url);
                        if tx.send((site.url.clone(), status)).is_err() {
                            break;
                        }
                    }
                });
        }
        self.results = Some(rx);
    }

    pub(super) fn poll(&mut self) -> bool {
        let Some(rx) = &self.results else {
            return false;
        };
        let mut changed = false;
        loop {
            match rx.try_recv() {
                Ok((url, status)) => {
                    self.statuses.insert(url, status);
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => return changed,
                Err(mpsc::TryRecvError::Disconnected) => break,
            }
        }
        self.results = None;
        for status in self.statuses.values_mut() {
            if *status == SiteStatus::Checking {
                *status = SiteStatus::Failed;
            }
        }
        true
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
        let sites = self.preferences.home_sites();
        let can_test = port.is_some() && self.home_site_test.results.is_none();
        let test_all = themed_secondary_button(
            palette,
            "home-site-test-all",
            self.locale.message(Message::HomeSiteTestAll),
        )
        .disabled(!can_test || sites.is_empty())
        .on_click(cx.listener(|this, _, _, cx| {
            if let Some(port) = this.state().1 {
                this.home_site_test
                    .start(port, this.preferences.home_sites());
                cx.notify();
            }
        }));

        let tile_at = |index: usize| {
            let site = &sites[index];
            let probe = site.clone();
            let status = self
                .home_site_test
                .statuses
                .get(&site.url)
                .copied()
                .unwrap_or_default();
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
                    let tone = proxy_feedback_color(palette, Some(ms));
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
                .flex_1()
                .min_w_0()
                .rounded_lg()
                .bg(rgb(palette.canvas))
                .px_3()
                .py(px(10.))
                .flex()
                .flex_col()
                .items_start()
                .gap(px(2.))
                .focus_visible(move |s| s.border_2().border_color(rgb(palette.focus)))
                .when(can_test, |el| {
                    el.cursor_pointer()
                        .hover(move |s| s.bg(rgb(palette.hover)))
                        .on_click(cx.listener(move |this, event, _, cx| {
                            if matches!(event, ClickEvent::Keyboard(_)) {
                                cx.stop_propagation();
                            }
                            if let Some(port) = this.state().1 {
                                this.home_site_test.start(port, vec![probe.clone()]);
                                cx.notify();
                            }
                        }))
                })
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(palette.muted))
                        .min_w_0()
                        .max_w_full()
                        .truncate()
                        .child(site.name.clone()),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .font_features(typography::tabular_nums())
                        .text_color(rgb(color))
                        .child(label),
                )
        };

        home_dashboard::card_header(
            palette,
            "home-site-test-card",
            "icons/globe.svg",
            self.locale.message(Message::HomeSiteTest),
            Some(
                div()
                    .flex()
                    .gap_1()
                    .child(
                        themed_secondary_button(
                            palette,
                            "home-sites-edit",
                            self.locale.message(Message::HomeSitesEdit),
                        )
                        .on_click(
                            cx.listener(|paw, _, window, cx| paw.open_sites_editor(window, cx)),
                        ),
                    )
                    .child(test_all)
                    .into_any_element(),
            ),
        )
        .child(
            div()
                .px_4()
                .py_3()
                .grid()
                .grid_cols(2)
                .gap_2()
                .children((0..sites.len()).map(tile_at))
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
                                    .font_weight(FontWeight::MEDIUM)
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
        .child(div().px_4().py_3().child(content))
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

#[cfg(test)]
mod site_tests {
    use super::{Arc, HomeSite, HomeSiteTestState, SiteStatus, mpsc};
    #[test]
    fn group_checks_can_overlap_and_remain_keyed_to_the_request_url() {
        use std::time::{Duration, Instant};
        let (started, observed) = mpsc::channel();
        let release = Arc::new(std::sync::Barrier::new(3));
        let worker_release = release.clone();
        let sites = ["a", "b"]
            .map(|name| HomeSite::parse(name, &format!("https://{name}.invalid/")).unwrap());
        let mut state = HomeSiteTestState::default();
        state.start_with(sites.to_vec(), move |url| {
            started.send(url.to_owned()).unwrap();
            worker_release.wait();
            SiteStatus::Reachable(if url.contains("a.invalid") { 12 } else { 34 })
        });
        let a = observed.recv_timeout(Duration::from_secs(3)).unwrap();
        let b = observed.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_ne!(a, b);
        release.wait();
        let deadline = Instant::now() + Duration::from_secs(3);
        while state.results.is_some() && Instant::now() < deadline {
            state.poll();
            std::thread::yield_now();
        }
        assert!(state.results.is_none());
        assert_eq!(state.statuses[&sites[0].url], SiteStatus::Reachable(12));
        assert_eq!(state.statuses[&sites[1].url], SiteStatus::Reachable(34));
    }
}
