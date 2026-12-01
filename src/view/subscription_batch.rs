use super::*;
use meow_paw::subscription_store::{RefreshError, RefreshedSubscription};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub(super) struct Progress {
    stop: Arc<AtomicBool>,
    running: bool,
    current: Option<SubscriptionId>,
    items: Vec<Item>,
}

struct Item {
    id: SubscriptionId,
    name: String,
    result: Option<Message>,
}

pub(super) fn refresh_saved(
    store: &mut SubscriptionStore,
    id: SubscriptionId,
    proxy_port: Option<u16>,
) -> Result<RefreshedSubscription, Message> {
    store
        .refresh_saved_via_proxy(id, proxy_port)
        .map_err(|error| match error {
            RefreshError::Read(_) => Message::SubscriptionReadFailed,
            RefreshError::Download(error) => subscription_download_feedback(error),
            RefreshError::Save(error) => {
                subscription_write_feedback(error, Message::SubscriptionRefreshSaveFailed)
            }
        })
}

impl Progress {
    fn message_for(&self, item: &Item) -> Message {
        item.result.unwrap_or_else(|| {
            if self.running && self.current == Some(item.id) {
                Message::DownloadingSubscription
            } else if self.running && !self.stop.load(Ordering::Acquire) {
                Message::SubscriptionBatchQueued
            } else {
                Message::SubscriptionBatchNotStarted
            }
        })
    }
}

impl Paw {
    fn can_batch_refresh(&self) -> bool {
        self.page == Page::Profiles
            && !self.subscription_paths.is_empty()
            && !self.subscription_busy
            && !self.subscription_entry_open
            && self.subscription_rename.is_none()
            && self.subscription_removal.is_none()
    }

    pub(super) fn subscription_batch_action(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        self.can_batch_refresh().then(|| {
            subscription_button(
                "batch-refresh-subscriptions",
                self.locale.message(Message::RefreshSubscriptions),
                false,
                cx,
            )
            .on_click(cx.listener(|paw, _, _, cx| paw.refresh_subscription_batch(cx)))
        })
    }

    pub(super) fn subscription_batch_summary(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let palette = self.content_palette();
        let progress = self.subscription_batch.as_ref()?;
        let stopping = progress.stop.load(Ordering::Acquire);
        let status = self.locale.message(if progress.running && !stopping {
            Message::SubscriptionBatchCancel
        } else if progress.running {
            Message::SubscriptionBatchStopping
        } else {
            Message::SubscriptionBatchDismiss
        });
        let cancel_or_dismiss = subscription_button("subscription-batch-cancel", status, false, cx)
            .disabled(progress.running && stopping)
            .on_click(cx.listener(|paw, _, _, cx| {
                let Some(progress) = paw.subscription_batch.as_ref() else {
                    return;
                };
                if progress.running {
                    progress.stop.store(true, Ordering::Release);
                } else {
                    paw.subscription_batch = None;
                }
                cx.notify();
            }));
        Some(
            themed_card(palette)
                .id("subscription-batch-summary")
                .test_support()
                .flex()
                .flex_col()
                .gap_2()
                .child(section_label(
                    palette,
                    self.locale.message(Message::SubscriptionBatchTitle),
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::SubscriptionBatchSaveOnly)),
                )
                .children(progress.items.iter().enumerate().map(|(ix, item)| {
                    let result = progress.message_for(item);
                    div()
                        .id(("subscription-batch-result", ix))
                        .test_support()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .text_sm()
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .child(item.name.clone()),
                        )
                        .child(
                            div()
                                .text_color(rgb(palette.muted))
                                .child(self.locale.message(result)),
                        )
                }))
                .child(cancel_or_dismiss),
        )
    }

    fn refresh_subscription_batch(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = self.preferences.subscription_dir() else {
            return;
        };
        let store = SubscriptionStore::new(dir);
        let mut seen = std::collections::HashSet::new();
        let ids: Vec<_> = self
            .subscription_paths
            .iter()
            .filter_map(|path| store.id_for_record(path))
            .filter(|&id| seen.insert(id))
            .collect();
        self.refresh_subscription_ids(ids, cx);
    }

    pub(super) fn refresh_subscription_ids(
        &mut self,
        ids: Vec<SubscriptionId>,
        cx: &mut Context<Self>,
    ) {
        if !self.can_batch_refresh() || ids.is_empty() {
            return;
        }
        let Some(dir) = self.preferences.subscription_dir() else {
            return;
        };
        let store = SubscriptionStore::new(dir);
        let proxy_port = self.subscription_proxy_port();
        let items = ids
            .iter()
            .map(|&id| Item {
                id,
                name: subscription_display_name(
                    self.locale,
                    id,
                    self.subscription_metadata
                        .get(&store.record_path(id))
                        .and_then(Option::as_ref),
                ),
                result: None,
            })
            .collect();
        let stop = Arc::new(AtomicBool::new(false));
        self.subscription_busy = true;
        self.subscription_busy_message = Message::DownloadingSubscription;
        self.subscription_notice = None;
        self.subscription_batch = Some(Progress {
            stop: stop.clone(),
            running: true,
            current: None,
            items,
        });
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let mut store = store;
            for id in ids {
                if stop.load(Ordering::Acquire) {
                    break;
                }
                if weak
                    .update(cx, |paw, cx| {
                        if let Some(progress) = &mut paw.subscription_batch {
                            progress.current = Some(id);
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
                let cancelled = stop.clone();
                let (returned_store, result) = cx
                    .background_executor()
                    .spawn(async move {
                        let result = if cancelled.load(Ordering::Acquire) {
                            None
                        } else {
                            Some(refresh_saved(&mut store, id, proxy_port))
                        };
                        (store, result)
                    })
                    .await;
                store = returned_store;
                let Some(result) = result else {
                    break;
                };
                if weak
                    .update(cx, |paw, cx| {
                        let notice = match result {
                            Ok(saved) => {
                                let path = saved.path();
                                #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                                let notice = if paw.desktop.as_ref().is_some_and(|desktop| {
                                    desktop.snapshot().profile.as_deref() == Some(path.as_path())
                                }) {
                                    Message::SubscriptionRefreshedNotApplied
                                } else {
                                    Message::SubscriptionRefreshed
                                };
                                #[cfg(not(any(
                                    target_os = "linux",
                                    target_os = "macos",
                                    windows
                                )))]
                                let notice = Message::SubscriptionRefreshed;
                                paw.subscription_metadata
                                    .insert(path, Some(saved.metadata()));
                                notice
                            }
                            Err(message) => message,
                        };
                        if let Some(progress) = &mut paw.subscription_batch {
                            progress.current = None;
                            if let Some(item) = progress.items.iter_mut().find(|item| item.id == id)
                            {
                                item.result = Some(notice);
                            }
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
            }
            let _ = weak.update(cx, |paw, cx| {
                if let Some(progress) = &mut paw.subscription_batch {
                    progress.running = false;
                    progress.current = None;
                }
                paw.subscription_busy = false;
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod ui_tests {
    extern crate gpui_kit as gpui;

    use super::{
        Arc, AtomicBool, Item, Locale, Message, Ordering, Page, Preferences, Progress, open,
    };
    use gpui_kit::{TestAppContext, test::TestWindowExt};
    use std::{cell::RefCell, rc::Rc};

    #[gpui_kit::test]
    fn subscription_batch_reports_each_result_and_can_stop_pending_items(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let first = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".parse().unwrap();
        let current = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".parse().unwrap();
        let later = "cccccccccccccccccccccccccccccccc".parse().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let observed_stop = stop.clone();
        let holder = Rc::new(RefCell::new(None));
        let capture = holder.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                None,
                (Page::Profiles, Locale::En),
                false,
                (Preferences::discover(false).0, None),
                window,
                cx,
            );
            paw.update(cx, |paw, _| {
                paw.subscription_busy = true;
                paw.subscription_batch = Some(Progress {
                    stop,
                    running: true,
                    current: Some(current),
                    items: vec![
                        Item {
                            id: first,
                            name: "First".into(),
                            result: Some(Message::SubscriptionRefreshedNotApplied),
                        },
                        Item {
                            id: current,
                            name: "Second".into(),
                            result: None,
                        },
                        Item {
                            id: later,
                            name: "Third".into(),
                            result: None,
                        },
                    ],
                });
            });
            *capture.borrow_mut() = Some(paw.clone());
            gpui_kit::base::Root::new(paw, window, cx)
        });
        let paw = holder.borrow_mut().take().unwrap();
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            assert!(window.find("subscription-batch-summary").visible());
            assert_eq!(
                paw.read(cx)
                    .subscription_batch
                    .as_ref()
                    .unwrap()
                    .message_for(&paw.read(cx).subscription_batch.as_ref().unwrap().items[2]),
                Message::SubscriptionBatchQueued
            );
            window.click("subscription-batch-cancel", cx);
            assert!(observed_stop.load(Ordering::Acquire));
            let batch = paw.read(cx).subscription_batch.as_ref().unwrap();
            assert_eq!(
                batch.message_for(&batch.items[0]),
                Message::SubscriptionRefreshedNotApplied
            );
            assert_eq!(
                batch.message_for(&batch.items[1]),
                Message::DownloadingSubscription
            );
            assert_eq!(
                batch.message_for(&batch.items[2]),
                Message::SubscriptionBatchNotStarted
            );
        });
    }
}
