//! Media/AI unlock checks (13 services) and per-node 204 route diagnostics.
use super::super::*;
use gpui_kit::component::progress::Progress;
use meow_paw::unlock::{
    MEDIA_SERVICES, MediaCategory, MediaResult, MediaStatus, default_media_results,
    merge_saved_media_results, probe_service,
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::view) enum UnlockTab {
    #[default]
    Media,
    Routes,
}

struct MediaJobShared {
    updates: Vec<MediaResult>,
    done: usize,
    finished: bool,
}

pub(in crate::view) struct MediaUnlockState {
    pub(in crate::view) results: Vec<MediaResult>,
    pub(in crate::view) running: bool,
    pub(in crate::view) total: usize,
    pub(in crate::view) done: usize,
    cancel: Option<Arc<AtomicBool>>,
    shared: Option<Arc<Mutex<MediaJobShared>>>,
}

impl MediaUnlockState {
    pub(in crate::view) fn from_saved(saved: &[MediaResult]) -> Self {
        Self {
            results: merge_saved_media_results(saved),
            running: false,
            total: 0,
            done: 0,
            cancel: None,
            shared: None,
        }
    }

    pub(in crate::view) fn start_batch(&mut self, port: u16, ids: Vec<&'static str>) {
        self.cancel();
        if ids.is_empty() {
            return;
        }
        for id in &ids {
            if let Some(entry) = self.results.iter_mut().find(|r| r.id == *id) {
                entry.status = MediaStatus::Checking;
            }
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new(MediaJobShared {
            updates: Vec::new(),
            done: 0,
            finished: false,
        }));
        self.running = true;
        self.total = ids.len();
        self.done = 0;
        self.cancel = Some(Arc::clone(&cancel));
        self.shared = Some(Arc::clone(&shared));

        let _ = std::thread::Builder::new()
            .name("paw-media-unlock".into())
            .spawn(move || {
                for (idx, id) in ids.into_iter().enumerate() {
                    if cancel.load(Ordering::Acquire) {
                        break;
                    }
                    let result = probe_service(port, id);
                    if let Ok(mut guard) = shared.lock()
                        && !cancel.load(Ordering::Acquire)
                    {
                        guard.updates.push(result);
                        guard.done = idx + 1;
                    }
                }
                if let Ok(mut guard) = shared.lock() {
                    guard.finished = true;
                }
            });
    }

    pub(in crate::view) fn cancel(&mut self) {
        if let Some(token) = self.cancel.take() {
            token.store(true, Ordering::Release);
        }
        self.shared = None;
        self.running = false;
        for entry in &mut self.results {
            if entry.status == MediaStatus::Checking {
                entry.status = MediaStatus::Cancelled;
            }
        }
    }

    pub(in crate::view) fn clear(&mut self) {
        self.cancel();
        self.results = default_media_results();
        self.total = 0;
        self.done = 0;
    }

    /// Returns `(changed, newly_finished)`.
    pub(in crate::view) fn poll(&mut self) -> (bool, bool) {
        let Some(shared) = &self.shared else {
            return (false, false);
        };
        let Ok(mut guard) = shared.lock() else {
            return (false, false);
        };
        let mut changed = false;
        if !guard.updates.is_empty() {
            for update in guard.updates.drain(..) {
                if let Some(slot) = self.results.iter_mut().find(|r| r.id == update.id) {
                    *slot = update;
                }
            }
            changed = true;
        }
        if self.done != guard.done {
            self.done = guard.done;
            changed = true;
        }
        let finished = guard.finished;
        drop(guard);
        if finished {
            self.shared = None;
            self.cancel = None;
            self.running = false;
            changed = true;
        }
        (changed, finished)
    }
}

fn category_label(locale: Locale, category: MediaCategory) -> &'static str {
    match category {
        MediaCategory::Streaming => locale.message(Message::UnlockCategoryStreaming),
        MediaCategory::Ai => locale.message(Message::UnlockCategoryAi),
        MediaCategory::Platform => locale.message(Message::UnlockCategoryPlatform),
    }
}

fn media_status_presentation(
    locale: Locale,
    palette: Palette,
    status: MediaStatus,
) -> (&'static str, u32, u32) {
    match status {
        MediaStatus::Unlocked => (
            locale.message(Message::UnlockStatusUnlocked),
            palette.good,
            palette.good_fill,
        ),
        MediaStatus::OriginalsOnly => (
            locale.message(Message::UnlockStatusOriginalsOnly),
            palette.up,
            palette.warn_fill,
        ),
        MediaStatus::Blocked => (
            locale.message(Message::UnlockStatusBlocked),
            palette.error,
            palette.error_fill,
        ),
        MediaStatus::Failed => (
            locale.message(Message::UnlockCheckFailed),
            palette.error,
            palette.error_fill,
        ),
        MediaStatus::TimedOut => (
            locale.message(Message::UnlockTimedOut),
            palette.error,
            palette.error_fill,
        ),
        MediaStatus::Checking => (
            locale.message(Message::UnlockStatusChecking),
            palette.accent,
            palette.accent_fill,
        ),
        MediaStatus::Cancelled => (
            locale.message(Message::UnlockCancelled),
            palette.muted,
            palette.canvas,
        ),
        MediaStatus::Pending => (
            locale.message(Message::UnlockNotRun),
            palette.muted,
            palette.canvas,
        ),
    }
}

impl Paw {
    pub(in crate::view) fn unlock(&self, wide: bool, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        let tab_bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                subscription_button(
                    "unlock-tab-media",
                    self.locale.message(Message::UnlockTabMedia),
                    self.unlock_tab == UnlockTab::Media,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.unlock_tab = UnlockTab::Media;
                    cx.notify();
                })),
            )
            .child(
                subscription_button(
                    "unlock-tab-routes",
                    self.locale.message(Message::UnlockTabRoutes),
                    self.unlock_tab == UnlockTab::Routes,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.unlock_tab = UnlockTab::Routes;
                    cx.notify();
                })),
            );

        let body = match self.unlock_tab {
            UnlockTab::Media => self.unlock_media_panel(wide, cx),
            UnlockTab::Routes => self.unlock_routes_panel(cx),
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .p_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(palette.line))
                    .bg(rgb(palette.surface))
                    .child(tab_bar),
            )
            .child(body)
    }

    fn unlock_media_panel(&self, wide: bool, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        let (_, port) = self.state();
        let running_engine = port.is_some();
        let busy = self.media_unlock.running;
        let can_check = running_engine && !busy;

        let progress_pct = if self.media_unlock.total > 0 {
            ((self.media_unlock.done as f32 / self.media_unlock.total as f32) * 100.0)
                .clamp(0.0, 100.0)
        } else {
            0.0
        };
        let unlocked_count = self
            .media_unlock
            .results
            .iter()
            .filter(|r| r.status == MediaStatus::Unlocked)
            .count();

        let toolbar = themed_card(palette)
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .items_start()
                            .gap_2()
                            .text_sm()
                            .text_color(rgb(palette.muted))
                            .child(line_icon("icons/radio-tower.svg", palette.muted, 16.))
                            .child(self.locale.message(Message::UnlockMediaDescription)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when(busy, |row| {
                                row.child(
                                    subscription_button(
                                        "media-unlock-cancel",
                                        self.locale.message(Message::UnlockCancel),
                                        false,
                                        cx,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.media_unlock.cancel();
                                            let _ = this.preferences.set_unlock_media_results(
                                                this.media_unlock.results.clone(),
                                            );
                                            cx.notify();
                                        },
                                    )),
                                )
                            })
                            .when(!busy, |row| {
                                row.child(
                                    subscription_button(
                                        "media-unlock-run-all",
                                        format!(
                                            "{} ({})",
                                            self.locale.message(Message::UnlockCheckAll),
                                            MEDIA_SERVICES.len()
                                        ),
                                        true,
                                        cx,
                                    )
                                    .disabled(!can_check)
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if let Some(port) = this.state().1 {
                                                let ids =
                                                    MEDIA_SERVICES.iter().map(|s| s.id).collect();
                                                this.media_unlock.start_batch(port, ids);
                                                cx.notify();
                                            }
                                        },
                                    )),
                                )
                            })
                            .child(
                                subscription_button(
                                    "media-unlock-clear",
                                    self.locale.message(Message::UnlockClearResults),
                                    false,
                                    cx,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.media_unlock.clear();
                                        let _ =
                                            this.preferences.set_unlock_media_results(Vec::new());
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            )
            .when(!running_engine, |card| {
                card.child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::HomeIpNeedEngine)),
                )
            })
            .when(busy, |card| {
                card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(palette.muted))
                                .child(format!(
                                    "{} · {}/{}",
                                    self.locale.message(Message::UnlockChecking),
                                    self.media_unlock.done,
                                    self.media_unlock.total
                                )),
                        )
                        .child(Progress::new("media-unlock-progress").value(progress_pct)),
                )
            })
            .when(!busy && unlocked_count > 0, |card| {
                card.child(div().text_xs().text_color(rgb(palette.good)).child(format!(
                    "{}: {unlocked_count}/{}",
                    self.locale.message(Message::UnlockStatusUnlocked),
                    MEDIA_SERVICES.len()
                )))
            });

        let cols = if wide { 3 } else { 2 };
        let mut grid = div().flex().flex_col().gap_2();
        let services: Vec<_> = MEDIA_SERVICES.iter().enumerate().collect();
        for chunk in services.chunks(cols) {
            let mut row = div().flex().gap_2().items_stretch();
            for &(index, service) in chunk {
                let result = self
                    .media_unlock
                    .results
                    .iter()
                    .find(|r| r.id == service.id);
                let status = result.map_or(MediaStatus::Pending, |r| r.status);
                let region = result.and_then(|r| r.region.clone());
                let elapsed = result.and_then(|r| r.elapsed_ms);
                let checked_at = result.and_then(|r| r.checked_at.clone());
                let (status_label, status_fg, status_bg) =
                    media_status_presentation(self.locale, palette, status);
                let service_id = service.id;
                let card = div()
                    .id(("media-service-card", index))
                    .min_w_0()
                    .flex_1()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(palette.line))
                    .border_l_4()
                    .border_color(rgb(status_fg))
                    .bg(rgb(palette.surface))
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(palette.text))
                                    .child(service.name),
                            )
                            .child(compact_chip(
                                category_label(self.locale, service.category),
                                palette.muted,
                                palette.canvas,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(compact_chip(status_label, status_fg, status_bg))
                            .when_some(region, |r, code| {
                                r.child(compact_chip(
                                    format!(
                                        "{}: {code}",
                                        self.locale.message(Message::UnlockRegion)
                                    ),
                                    palette.accent,
                                    palette.accent_fill,
                                ))
                            })
                            .when_some(elapsed, |r, ms| {
                                r.child(compact_chip(
                                    format!("{ms} ms"),
                                    palette.muted,
                                    palette.canvas,
                                ))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .text_color(rgb(palette.muted))
                                    .child(checked_at.unwrap_or_else(|| "—".into())),
                            )
                            .child(
                                semantic_secondary_button(
                                    palette,
                                    ("media-retry", index),
                                    self.locale.message(Message::UnlockRetry),
                                )
                                .disabled(!can_check)
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        if let Some(port) = this.state().1 {
                                            this.media_unlock.start_batch(port, vec![service_id]);
                                            cx.notify();
                                        }
                                    },
                                )),
                            ),
                    );
                row = row.child(card);
            }
            for _ in chunk.len()..cols {
                row = row.child(div().flex_1());
            }
            grid = grid.child(row);
        }

        div().flex().flex_col().gap_3().child(toolbar).child(grid)
    }

    fn unlock_routes_panel(&self, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            use meow_paw::{
                app::EngineStatus,
                unlock::{Phase, ROUTE_LIMIT, Status},
            };

            let state = &self.snapshot.unlock;
            let running = matches!(self.snapshot.engine, EngineStatus::Running { .. });
            let active = running && state.phase == Phase::Checking;
            let show_cancel = active || running && state.phase == Phase::Cancelling;
            let inventory = self
                .snapshot
                .inventory
                .as_ref()
                .filter(|_| running && !self.snapshot.inventory_stale);
            let groups: Vec<_> = inventory
                .into_iter()
                .flat_map(|inventory| inventory.groups.iter())
                .filter_map(|(name, group)| (!group.hidden).then_some(name))
                .collect();
            let can_run = self.desktop.is_some()
                && self.snapshot.applying_profile.is_none()
                && !state.is_busy();
            let summary = match (&self.snapshot.engine, &state.phase) {
                (EngineStatus::Starting, _) => Some(Message::OverviewStarting),
                (EngineStatus::Stopping, _) => Some(Message::Stopping),
                (_, _) if !running => Some(Message::UnlockApplyProfile),
                (_, _) if self.snapshot.applying_profile.is_some() => Some(Message::Applying),
                (_, Phase::Idle) if state.is_busy() => Some(Message::UnlockCancelling),
                (_, Phase::Idle) if inventory.is_none() => Some(Message::OverviewRouteUnavailable),
                (_, Phase::Idle) if groups.is_empty() => Some(Message::NoProxyGroups),
                (_, Phase::Idle) => None,
                (_, Phase::Checking) => Some(Message::UnlockChecking),
                (_, Phase::Cancelling) => Some(Message::UnlockCancelling),
                (_, Phase::Unsupported) => Some(Message::UnlockUnsupportedCore),
                (_, Phase::NoRoutes) => Some(Message::UnlockNoRoutes),
                (_, Phase::Complete) => Some(Message::UnlockComplete),
                (_, Phase::Cancelled) => Some(Message::UnlockCancelled),
                (_, Phase::Unavailable) => Some(Message::UnlockUnavailableDetail),
            };
            let total_checks = state.rows.len() * 2;
            let done_checks = state
                .rows
                .iter()
                .flat_map(|r| r.checks)
                .filter(|status| !matches!(status, Status::Pending))
                .count();
            let progress_pct = if total_checks > 0 {
                ((done_checks as f32 / total_checks as f32) * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            };
            let show_groups = !groups.is_empty() && !matches!(state.phase, Phase::Unsupported);
            let last_group = self
                .last_unlock_group
                .clone()
                .filter(|name| groups.contains(&name));
            let group_buttons = groups.into_iter().enumerate().map(|(index, name)| {
                let group = name.clone();
                let mut label = safe_rule_set_text(&group, "");
                if label.trim().is_empty() {
                    label = format!(
                        "{} {}",
                        self.locale.message(Message::UnlockGroup),
                        index + 1
                    );
                }
                SemanticButton::new(("unlock-group", index))
                    .accessibility_label(label.clone())
                    .disabled(!can_run)
                    .max_w(px(248.))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(rgb(if can_run {
                        palette.accent_fill
                    } else {
                        palette.canvas
                    }))
                    .text_color(rgb(if can_run {
                        palette.accent
                    } else {
                        palette.muted
                    }))
                    .child(div().truncate().child(label))
                    .when(can_run, |button| {
                        button
                            .cursor_pointer()
                            .hover(move |style| style.bg(rgb(palette.hover)))
                            .focus_visible(move |style| {
                                style.border_2().border_color(rgb(palette.accent))
                            })
                            .on_click(cx.listener(move |this, event, _, cx| {
                                if matches!(event, ClickEvent::Keyboard(_)) {
                                    cx.stop_propagation();
                                }
                                this.last_unlock_group = Some(group.clone());
                                if let Some(desktop) = &this.desktop {
                                    this.error = desktop
                                        .run_unlock(this.snapshot.probe_epoch, &group)
                                        .err()
                                        .map(|_| {
                                            this.locale
                                                .message(Message::UnlockUnavailableDetail)
                                                .into()
                                        });
                                }
                                this.refresh();
                                cx.notify();
                            }))
                    })
            });
            let setup = themed_card(palette)
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap_2()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(line_icon("icons/radio-tower.svg", palette.muted, 16.))
                        .child(self.locale.unlock_manual_detail(ROUTE_LIMIT)),
                )
                .when_some(summary, |panel, message| {
                    panel.child(
                        div()
                            .text_sm()
                            .text_color(rgb(palette.muted))
                            .child(self.locale.message(message)),
                    )
                })
                .when(active && total_checks > 0, |panel| {
                    panel.child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(palette.muted))
                                    .child(format!("{done_checks}/{total_checks}")),
                            )
                            .child(Progress::new("unlock-routes-progress").value(progress_pct)),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .when(show_cancel, |row| {
                            row.child(
                                subscription_button(
                                    "unlock-cancel",
                                    self.locale.message(Message::UnlockCancel),
                                    false,
                                    cx,
                                )
                                .disabled(!active)
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if let Some(desktop) = &this.desktop {
                                            desktop.cancel_unlock();
                                        }
                                        this.refresh();
                                        cx.notify();
                                    },
                                )),
                            )
                        })
                        .when_some(last_group.filter(|_| can_run), |row, group| {
                            row.child(
                                subscription_button(
                                    "unlock-retest",
                                    self.locale.message(Message::UnlockRetest),
                                    false,
                                    cx,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        if let Some(desktop) = &this.desktop {
                                            this.error = desktop
                                                .run_unlock(this.snapshot.probe_epoch, &group)
                                                .err()
                                                .map(|_| {
                                                    this.locale
                                                        .message(Message::UnlockUnavailableDetail)
                                                        .into()
                                                });
                                        }
                                        this.refresh();
                                        cx.notify();
                                    },
                                )),
                            )
                        }),
                )
                .when(show_groups, |panel| {
                    panel
                        .child(section_label(
                            palette,
                            self.locale.message(Message::UnlockChooseGroup),
                        ))
                        .child(div().flex().flex_wrap().gap_2().children(group_buttons))
                });
            let ranked = state.phase == Phase::Complete && state.rows.len() > 1;
            let message = |key| self.locale.message(key);
            let result_text = |status| match status {
                Status::Passed { elapsed_ms } => {
                    format!("{} · {elapsed_ms} ms", message(Message::UnlockPassed))
                }
                Status::Http(code) => format!("HTTP {code}"),
                Status::Pending => message(Message::UnlockPending).to_owned(),
                Status::NotRun => message(Message::UnlockNotRun).to_owned(),
                Status::TimedOut => message(Message::UnlockTimedOut).to_owned(),
                Status::Failed => message(Message::UnlockCheckFailed).to_owned(),
                Status::Cancelled => message(Message::UnlockCancelled).to_owned(),
            };
            let rows = state.rows.iter().enumerate().map(|(index, row)| {
                let label = safe_rule_set_text(&row.route, message(Message::RuleSetRedacted));
                let heading = if ranked {
                    format!("{}. {label}", index + 1)
                } else {
                    label
                };
                div()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(palette.line))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(heading))
                    .child(div().flex().flex_wrap().gap_3().children(
                        ["Google", "Cloudflare"].into_iter().zip(row.checks).map(
                            |(label, status)| {
                                let color = if matches!(status, Status::Passed { .. }) {
                                    palette.good
                                } else {
                                    palette.muted
                                };
                                div()
                                    .min_w(px(124.))
                                    .flex()
                                    .flex_col()
                                    .child(section_label(palette, label))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_sm()
                                            .text_color(rgb(color))
                                            .when(
                                                matches!(status, Status::Passed { .. }),
                                                |value| {
                                                    value.child(line_icon(
                                                        "icons/circle-check.svg",
                                                        color,
                                                        13.,
                                                    ))
                                                },
                                            )
                                            .child(result_text(status)),
                                    )
                            },
                        ),
                    ))
            });
            div().flex().flex_col().gap_3().child(setup).when(
                running && !state.rows.is_empty(),
                |page| {
                    page.child(
                        themed_card(palette)
                            .when(ranked, |results| {
                                results.child(
                                    div()
                                        .pb_3()
                                        .text_sm()
                                        .text_color(rgb(palette.muted))
                                        .child(message(Message::UnlockRankDetail)),
                                )
                            })
                            .children(rows),
                    )
                },
            )
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            let _ = cx;
            empty_state::themed_panel(
                palette,
                EmptyArt::Unsupported,
                self.locale.message(Message::Unavailable),
                self.locale.message(Message::UnlockPlatformUnavailable),
            )
        }
    }
}
