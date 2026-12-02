//! Media/AI unlock checks (13 services) and per-node 204 route diagnostics.
use super::super::*;
use gpui_kit::component::progress::Progress;
use meow_paw::unlock::{
    MEDIA_SERVICES, MediaCategory, MediaResult, MediaStatus, default_media_results,
    format_region_with_flag, merge_saved_media_results, probe_service,
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

const MEDIA_CONCURRENCY: usize = 4;
const MEDIA_CARD_MIN_WIDTH: f32 = 280.;
const MEDIA_CARD_GAP: f32 = 12.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::view) enum UnlockTab {
    #[default]
    Media,
    Routes,
}

struct MediaJobShared {
    updates: Vec<MediaResult>,
    done: usize,
    active_workers: usize,
}

pub(in crate::view) struct MediaUnlockState {
    pub(in crate::view) results: Vec<MediaResult>,
    pub(in crate::view) running: bool,
    pub(in crate::view) total: usize,
    pub(in crate::view) done: usize,
    cancel: Option<Arc<AtomicBool>>,
    shared: Option<Arc<Mutex<MediaJobShared>>>,
    single_updates: Arc<Mutex<Vec<MediaResult>>>,
    single_inflight: usize,
    single_cancel: Arc<AtomicBool>,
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
            single_updates: Arc::new(Mutex::new(Vec::new())),
            single_inflight: 0,
            single_cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(in crate::view) fn has_inflight(&self) -> bool {
        self.running || self.single_inflight > 0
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
        let workers = ids.len().min(MEDIA_CONCURRENCY);
        let queue = Arc::new(Mutex::new(VecDeque::from(ids)));
        let cancel = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new(MediaJobShared {
            updates: Vec::new(),
            done: 0,
            active_workers: workers,
        }));
        self.running = true;
        self.total = queue.lock().map(|q| q.len()).unwrap_or(0);
        self.done = 0;
        self.cancel = Some(Arc::clone(&cancel));
        self.shared = Some(Arc::clone(&shared));

        for worker_idx in 0..workers {
            let queue = Arc::clone(&queue);
            let cancel = Arc::clone(&cancel);
            let shared = Arc::clone(&shared);
            let _ = std::thread::Builder::new()
                .name(format!("paw-media-unlock-{worker_idx}"))
                .spawn(move || {
                    loop {
                        if cancel.load(Ordering::Acquire) {
                            break;
                        }
                        let next = queue.lock().ok().and_then(|mut q| q.pop_front());
                        let Some(id) = next else {
                            break;
                        };
                        let result = probe_service(port, id);
                        if let Ok(mut guard) = shared.lock()
                            && !cancel.load(Ordering::Acquire)
                        {
                            guard.updates.push(result);
                            guard.done += 1;
                        }
                    }
                    if let Ok(mut guard) = shared.lock() {
                        guard.active_workers = guard.active_workers.saturating_sub(1);
                    }
                });
        }
    }

    /// Retry one service independently without cancelling or blocking other retries.
    pub(in crate::view) fn retry_single(&mut self, port: u16, id: &'static str) {
        if let Some(entry) = self.results.iter_mut().find(|r| r.id == id) {
            if entry.status == MediaStatus::Checking {
                return;
            }
            entry.status = MediaStatus::Checking;
        }
        self.single_inflight += 1;
        let updates = Arc::clone(&self.single_updates);
        let cancel = Arc::clone(&self.single_cancel);
        let _ = std::thread::Builder::new()
            .name(format!("paw-media-retry-{id}"))
            .spawn(move || {
                let result = probe_service(port, id);
                if !cancel.load(Ordering::Acquire)
                    && let Ok(mut guard) = updates.lock()
                {
                    guard.push(result);
                }
            });
    }

    pub(in crate::view) fn cancel(&mut self) {
        if let Some(token) = self.cancel.take() {
            token.store(true, Ordering::Release);
        }
        self.single_cancel.store(true, Ordering::Release);
        self.single_cancel = Arc::new(AtomicBool::new(false));
        self.single_updates = Arc::new(Mutex::new(Vec::new()));
        self.single_inflight = 0;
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
        let mut changed = false;
        let mut finished_any = false;
        if let Ok(mut singles) = self.single_updates.lock()
            && !singles.is_empty()
        {
            for update in singles.drain(..) {
                self.single_inflight = self.single_inflight.saturating_sub(1);
                if let Some(slot) = self.results.iter_mut().find(|r| r.id == update.id) {
                    *slot = update;
                }
                changed = true;
                finished_any = true;
            }
        }
        let mut batch_finished = false;
        if let Some(shared) = &self.shared
            && let Ok(mut guard) = shared.lock()
        {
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
            batch_finished = guard.active_workers == 0;
        }
        if batch_finished {
            self.shared = None;
            self.cancel = None;
            self.running = false;
            return (true, true);
        }
        (changed, finished_any)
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
        MediaStatus::Unverified => (
            locale.message(Message::UnlockStatusUnverified),
            palette.warn,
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

fn media_columns(width: Pixels) -> usize {
    // Leave room for the service name, retry control, and localized result details.
    ((f32::from(width) + MEDIA_CARD_GAP) / (MEDIA_CARD_MIN_WIDTH + MEDIA_CARD_GAP))
        .floor()
        .clamp(1., 3.) as usize
}

impl Paw {
    pub(in crate::view) fn unlock(
        &self,
        viewport: Pixels,
        tools: &mut PageTools,
        cx: &mut Context<Self>,
    ) -> Div {
        let chrome = self.chrome_palette();
        let tab_bar = segmented_trough(chrome)
            .child(
                segmented_item(
                    chrome,
                    "unlock-tab-media",
                    self.locale.message(Message::UnlockTabMedia),
                    self.unlock_tab == UnlockTab::Media,
                    false,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.unlock_tab = UnlockTab::Media;
                    cx.notify();
                })),
            )
            .child(
                segmented_item(
                    chrome,
                    "unlock-tab-routes",
                    self.locale.message(Message::UnlockTabRoutes),
                    self.unlock_tab == UnlockTab::Routes,
                    false,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.unlock_tab = UnlockTab::Routes;
                    cx.notify();
                })),
            );
        let body = match self.unlock_tab {
            UnlockTab::Media => self.unlock_media_panel(viewport, tools, cx),
            UnlockTab::Routes => self.unlock_routes_panel(cx),
        };
        if viewport < px(470.) {
            tools.toolbar = Some(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_2()
                    .child(tab_bar)
                    .children(tools.toolbar.take())
                    .into_any_element(),
            );
        } else {
            tools.actions = Some(tab_bar.into_any_element());
        }
        body
    }

    fn unlock_media_panel(
        &self,
        viewport: Pixels,
        tools: &mut PageTools,
        cx: &mut Context<Self>,
    ) -> Div {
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
        let any_checked = self
            .media_unlock
            .results
            .iter()
            .any(|r| r.status != MediaStatus::Pending);

        tools.toolbar = Some(
            controls::row()
                .flex_wrap()
                .when(busy, |row| {
                    row.child(
                        semantic_secondary_button(
                            palette,
                            "media-unlock-cancel",
                            self.locale.message(Message::UnlockCancel),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.media_unlock.cancel();
                            let _ = this
                                .preferences
                                .set_unlock_media_results(this.media_unlock.results.clone());
                            cx.notify();
                        })),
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
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(port) = this.state().1 {
                                let ids = MEDIA_SERVICES.iter().map(|s| s.id).collect();
                                this.media_unlock.start_batch(port, ids);
                                cx.notify();
                            }
                        })),
                    )
                })
                .child(
                    semantic_secondary_button_state(
                        palette,
                        "media-unlock-clear",
                        self.locale.message(Message::UnlockClearResults),
                        !any_checked || busy,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.media_unlock.clear();
                        let _ = this.preferences.set_unlock_media_results(Vec::new());
                        cx.notify();
                    })),
                )
                .into_any_element(),
        );
        let summary = themed_card(palette)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .id("unlock-media-description")
                    .test_support()
                    .w_full()
                    .min_w_0()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(self.locale.message(Message::UnlockMediaDescription)),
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
                                .font_features(typography::tabular_nums())
                                .text_xs()
                                .text_color(rgb(palette.muted))
                                .child(format!(
                                    "{} · {}/{}",
                                    self.locale.message(Message::UnlockChecking),
                                    self.media_unlock.done,
                                    self.media_unlock.total
                                )),
                        )
                        .child(
                            Progress::new("media-unlock-progress")
                                .h(px(6.))
                                .value(progress_pct),
                        ),
                )
            })
            .when(!busy && any_checked, |card| {
                card.child(
                    div()
                        .font_features(typography::tabular_nums())
                        .text_xs()
                        .text_color(rgb(if unlocked_count > 0 {
                            palette.good
                        } else {
                            palette.muted
                        }))
                        .child(format!(
                            "{}: {unlocked_count}/{}",
                            self.locale.message(Message::UnlockStatusUnlocked),
                            MEDIA_SERVICES.len()
                        )),
                )
            });

        let cols = media_columns(viewport);
        let mut grid = div().flex().flex_col().gap(px(MEDIA_CARD_GAP));
        let services: Vec<_> = MEDIA_SERVICES.iter().enumerate().collect();
        for chunk in services.chunks(cols) {
            let mut row = div().flex().gap(px(MEDIA_CARD_GAP)).items_start();
            for &(index, service) in chunk {
                let result = self
                    .media_unlock
                    .results
                    .iter()
                    .find(|r| r.id == service.id);
                let status = result.map_or(MediaStatus::Pending, |r| r.status);
                let region = result.and_then(|r| r.region.as_deref());
                let elapsed = result.and_then(|r| r.elapsed_ms);
                let checked_at = result.and_then(|r| r.checked_at.as_deref());
                let (status_label, status_fg, status_bg) =
                    media_status_presentation(self.locale, palette, status);
                let stripe = if status == MediaStatus::Pending {
                    palette.line
                } else {
                    status_fg
                };
                let service_id = service.id;
                let can_retry = running_engine && status != MediaStatus::Checking;
                let name = match (self.locale, service_id) {
                    (Locale::ZhCn, "bilibili") => "哔哩哔哩（中国大陆）",
                    (Locale::ZhCn, "bilibili-hk-mo-tw") => "哔哩哔哩（港澳台）",
                    (Locale::ZhCn, "bahamut") => "巴哈姆特动画疯",
                    _ => service.name,
                };
                let pill = |fg, bg| {
                    div()
                        .rounded_full()
                        .px_2()
                        .py(px(2.))
                        .bg(rgb(bg))
                        .text_size(px(12.))
                        .line_height(px(17.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(fg))
                };
                let card =
                    card_surface(palette)
                        .id(("media-service-card", index))
                        .test_support()
                        .relative()
                        .overflow_hidden()
                        .min_w_0()
                        .flex_1()
                        .py(px(10.))
                        .px_3()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top_1()
                                .bottom_1()
                                .w(px(3.))
                                .rounded_full()
                                .bg(rgb(stripe)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    typography::card_title(palette, name)
                                        .id(("media-service-title", index))
                                        .test_support()
                                        .min_w_0()
                                        .line_clamp(2)
                                        .text_ellipsis(),
                                )
                                .child(
                                    ghost_icon_button(
                                        palette,
                                        ("media-retry", index),
                                        UiIcon::RefreshCw,
                                        self.locale.message(Message::UnlockRetry),
                                        !can_retry,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if let Some(port) = this.state().1 {
                                                this.media_unlock.retry_single(port, service_id);
                                                cx.notify();
                                            }
                                        },
                                    )),
                                ),
                        )
                        .child(
                            div()
                                .id(("media-service-status", index))
                                .test_support()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_1()
                                .child(pill(status_fg, status_bg).flex_shrink_0().child(
                                    SharedString::from(status_label).test_text(status_label),
                                ))
                                .when_some(region, |row, code| {
                                    row.child(
                                        pill(palette.accent, palette.accent_fill)
                                            .id(("media-service-region", index))
                                            .test_support()
                                            .max_w_full()
                                            .min_w_0()
                                            .truncate()
                                            .child(format!(
                                                "{}: {}",
                                                self.locale.message(Message::UnlockRegion),
                                                format_region_with_flag(code)
                                            )),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .pt_1()
                                .border_t_1()
                                .border_color(rgb(palette.divider))
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(typography::caption(
                                            palette,
                                            category_label(self.locale, service.category),
                                        ))
                                        .when_some(elapsed, |row, ms| {
                                            row.child(
                                                typography::caption(palette, format!("{ms} ms"))
                                                    .id(("media-service-elapsed", index))
                                                    .test_support()
                                                    .font_features(typography::tabular_nums())
                                                    .flex_shrink_0(),
                                            )
                                        }),
                                )
                                .when_some(checked_at, |footer, time| {
                                    let time = SharedString::from(time.to_owned());
                                    footer.child(
                                        typography::caption(palette, time.clone())
                                            .id(("media-service-checked-at", index))
                                            .test_support()
                                            .font_features(typography::tabular_nums())
                                            .min_w_0()
                                            .text_right()
                                            .truncate()
                                            .test_text(time),
                                    )
                                }),
                        );
                row = row.child(card);
            }
            for _ in chunk.len()..cols {
                row = row.child(div().flex_1());
            }
            grid = grid.child(row);
        }

        div().flex().flex_col().gap_3().child(summary).child(grid)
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
                        .id("unlock-routes-description")
                        .test_support()
                        .w_full()
                        .min_w_0()
                        .text_sm()
                        .text_color(rgb(palette.muted))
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
                                    .font_features(typography::tabular_nums())
                                    .text_xs()
                                    .text_color(rgb(palette.muted))
                                    .child(format!("{done_checks}/{total_checks}")),
                            )
                            .child(
                                Progress::new("unlock-routes-progress")
                                    .h(px(6.))
                                    .value(progress_pct),
                            ),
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
                            let label = format!(
                                "{} ({})",
                                self.locale.message(Message::UnlockRetest),
                                safe_rule_set_text(&group, "")
                            );
                            row.child(
                                subscription_button("unlock-retest", label, false, cx).on_click(
                                    cx.listener(move |this, _, _, cx| {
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
                                    }),
                                ),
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
                    .when(index > 0 || ranked, |row| {
                        row.border_t_1().border_color(rgb(palette.divider))
                    })
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::MEDIUM).child(heading))
                    .child(div().flex().flex_wrap().gap_3().children(
                        ["Google", "Cloudflare"].into_iter().zip(row.checks).map(
                            |(label, status)| {
                                let (fg, bg) = match status {
                                    Status::Passed { .. } => (palette.good, palette.good_fill),
                                    Status::Failed | Status::TimedOut | Status::Http(_) => {
                                        (palette.error, palette.error_fill)
                                    }
                                    _ => (palette.muted, palette.canvas),
                                };
                                div()
                                    .min_w(px(140.))
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(section_label(palette, label))
                                    .child(
                                        div().flex().items_center().child(
                                            div()
                                                .font_features(typography::tabular_nums())
                                                .rounded_full()
                                                .px_2()
                                                .py(px(2.))
                                                .bg(rgb(bg))
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(fg))
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .when(
                                                    matches!(status, Status::Passed { .. }),
                                                    |value| {
                                                        value.child(line_icon(
                                                            UiIcon::CircleCheck,
                                                            fg,
                                                            12.,
                                                        ))
                                                    },
                                                )
                                                .child(result_text(status)),
                                        ),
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

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod tests {
    use super::{MEDIA_CARD_GAP, MediaStatus};
    use crate::{
        preferences::Preferences,
        view::{Page, open},
    };
    use gpui_kit::{App, TestAppContext, Window, px, test::TestWindowExt};
    use meow_paw::i18n::{Locale, Message};
    use std::{cell::RefCell, rc::Rc};

    extern crate gpui_kit as gpui;

    #[gpui_kit::test]
    fn media_cards_fit_the_workspace_and_keep_optional_results_visible(cx: &mut TestAppContext) {
        const CHECKED_AT: &str = "2026-12-02 10:00:00 UTC";
        cx.update(gpui_kit::init);
        for locale in [Locale::En, Locale::ZhCn] {
            let holder = Rc::new(RefCell::new(None));
            let capture = holder.clone();
            let (_, ui) = cx.add_window_view(move |window, cx| {
                let paw = open(
                    None,
                    None,
                    (Page::Unlock, locale),
                    false,
                    (Preferences::default(), None),
                    window,
                    cx,
                );
                *capture.borrow_mut() = Some(paw.clone());
                gpui_kit::base::Root::new(paw, window, cx)
            });
            let paw = holder.borrow_mut().take().unwrap();
            for dark in [false, true] {
                for (width, height, columns) in [
                    (520., 520., 1usize),
                    (640., 600., 1),
                    (760., 738., 2),
                    (1120., 738., 3),
                ] {
                    ui.simulate_resize(gpui_kit::size(px(width), px(height)));
                    ui.update(|window, cx| {
                        let render = |window: &mut Window, cx: &mut App| {
                            window.render_frame(cx);
                            let first = window.find(("media-service-card", 0usize)).bounds();
                            let next_row = window.find(("media-service-card", columns)).bounds();
                            assert_eq!(first.left(), next_row.left());
                            assert_eq!(next_row.top() - first.bottom(), px(MEDIA_CARD_GAP));
                            assert!(first.right() <= px(width));
                            let title = window.find(("media-service-title", 0usize)).bounds();
                            let retry = window.find(("media-retry", 0usize)).bounds();
                            assert!(title.right() < retry.left());
                            assert!(first.contains(&retry.center()));
                            for index in 1..columns {
                                let peer = window.find(("media-service-card", index)).bounds();
                                assert_eq!(peer.top(), first.top());
                                assert!(peer.right() <= px(width));
                            }
                            first
                        };
                        window.activate_window();
                        paw.update(cx, |paw, cx| {
                            paw.set_dark_preview(dark, cx);
                            paw.media_unlock.clear();
                            cx.notify();
                        });
                        let pending = render(window, cx);
                        assert!(
                            (px(99.)..=px(109.)).contains(&pending.size.height),
                            "{pending:?}"
                        );
                        assert!(
                            window
                                .try_find(("media-service-checked-at", 0usize))
                                .is_none()
                        );
                        assert!(window.try_find(("media-service-region", 0usize)).is_none());
                        assert!(
                            gpui_kit::base::test_support::texts(window)
                                .iter()
                                .any(|text| {
                                    text.visible()
                                        && text.text() == locale.message(Message::UnlockNotRun)
                                })
                        );

                        paw.update(cx, |paw, cx| {
                            let result = &mut paw.media_unlock.results[0];
                            result.status = MediaStatus::Unlocked;
                            result.region = Some("Example long region name ".repeat(16));
                            result.checked_at = Some(CHECKED_AT.into());
                            result.elapsed_ms = Some(4_075);
                            cx.notify();
                        });
                        let checked = render(window, cx);
                        let region = window.find(("media-service-region", 0usize)).bounds();
                        let time = window.find(("media-service-checked-at", 0usize)).bounds();
                        let elapsed = window.find(("media-service-elapsed", 0usize)).bounds();
                        let status = window.find(("media-service-status", 0usize)).bounds();
                        assert!(checked.contains(&region.center()));
                        assert!(region.right() < checked.right(), "{region:?} {checked:?}");
                        assert!(checked.contains(&time.center()));
                        assert_eq!(time.size.width, checked.size.width - px(26.));
                        assert!(time.size.width >= px(250.));
                        assert!(status.bottom() < elapsed.top());
                        assert!(elapsed.bottom() < time.top());
                        assert!(elapsed.right() < checked.right());
                        assert!(
                            gpui_kit::base::test_support::texts(window)
                                .iter()
                                .any(|text| { text.visible() && text.text() == CHECKED_AT })
                        );
                        if columns > 1 {
                            let peer = window.find(("media-service-card", 1usize)).bounds();
                            assert_eq!(peer.size.height, pending.size.height);
                        }
                    });
                }
            }
        }
    }
}
