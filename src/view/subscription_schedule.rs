use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

const POLL_INTERVAL: Duration = Duration::from_secs(60);

fn unix_now() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|now| now.as_secs())
}

fn next_due<'a>(
    paths: &'a [PathBuf],
    metadata: &HashMap<PathBuf, Option<SubscriptionMetadata>>,
    now: u64,
) -> Option<&'a Path> {
    paths
        .iter()
        .filter_map(|path| {
            let due = metadata.get(path)?.as_ref()?.automatic_refresh_due_at?;
            (due <= now).then_some((due, path))
        })
        .min()
        .map(|(_, path)| path.as_path())
}

impl Paw {
    pub(super) fn subscription_schedule_action(
        &self,
        id: SubscriptionId,
        path: &Path,
        name: &str,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let palette = self.content_palette();
        if self.subscription_busy
            || self.subscription_entry_open
            || self.subscription_rename.is_some()
            || self.subscription_removal.is_some()
        {
            return None;
        }
        let metadata = self.subscription_metadata.get(path)?.as_ref()?;
        let enable = metadata.automatic_refresh_due_at.is_none();
        let label = self.locale.message(if enable {
            Message::SubscriptionEnableAuto
        } else {
            Message::SubscriptionDisableAuto
        });
        Some(
            profile_action_button(
                palette,
                SharedString::from(format!("schedule-subscription:{path:?}")),
                label,
                name,
            )
            .on_click(cx.listener(move |paw, event, _, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    cx.stop_propagation();
                }
                let Some(now) = unix_now() else {
                    return;
                };
                paw.run_subscription_task(
                    Message::SubscriptionSavingAuto,
                    Message::SubscriptionAutoSaved,
                    cx,
                    move |store| {
                        let metadata =
                            store
                                .set_automatic_refresh(id, enable, now)
                                .map_err(|error| {
                                    subscription_write_feedback(
                                        error,
                                        Message::SubscriptionAutoSaveFailed,
                                    )
                                })?;
                        Ok((store.record_path(id), Some(metadata)))
                    },
                );
            })),
        )
    }

    pub(super) fn start_subscription_scheduler(&self, cx: &mut Context<Self>) {
        // --no-preferences, deterministic GUI tests, and screenshots are
        // intentionally isolated from persisted network opt-ins.
        if cfg!(test) || self.preferences.subscription_dir().is_none() {
            return;
        }
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor().timer(POLL_INTERVAL).await;
                if weak
                    .update(cx, |paw, cx| paw.schedule_one_due_refresh(cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn schedule_one_due_refresh(&mut self, cx: &mut Context<Self>) {
        if self.subscription_busy
            || self.subscription_entry_open
            || self.subscription_rename.is_some()
            || self.subscription_removal.is_some()
        {
            return;
        }
        let (Some(now), Some(dir)) = (unix_now(), self.preferences.subscription_dir()) else {
            return;
        };
        let Some(path) = next_due(&self.subscription_paths, &self.subscription_metadata, now)
        else {
            return;
        };
        let mut store = SubscriptionStore::new(dir);
        let Some(id) = store.id_for_record(path) else {
            return;
        };
        self.subscription_busy = true;
        self.subscription_busy_message = Message::DownloadingSubscription;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let (path, metadata, notice) = cx
                .background_executor()
                .spawn(async move {
                    let result = store.refresh_automatic_if_due(id, now);
                    let notice = match result {
                        Ok(Some(_)) => Some(Message::SubscriptionAutoRefreshed),
                        Ok(None) => None,
                        Err(_) => Some(Message::SubscriptionAutoRefreshFailed),
                    };
                    // Refresh metadata even on failed downloads: the reservation
                    // advanced the due timestamp and prevents a tight retry loop.
                    (store.record_path(id), store.metadata(id).ok(), notice)
                })
                .await;
            let _ = weak.update(cx, |paw, cx| {
                paw.subscription_busy = false;
                if paw.subscription_paths.contains(&path) {
                    paw.subscription_metadata.insert(path, metadata);
                }
                if let Some(notice) = notice {
                    paw.subscription_notice = Some(notice);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::next_due;
    use meow_paw::subscription_store::SubscriptionMetadata;
    use std::{collections::HashMap, path::PathBuf};

    #[test]
    fn scheduler_chooses_one_earliest_known_managed_record() {
        let manual = PathBuf::from("manual");
        let due = PathBuf::from("due");
        let later = PathBuf::from("later");
        let outside = PathBuf::from("outside");
        let info = |automatic_refresh_due_at| {
            Some(SubscriptionMetadata {
                name: None,
                interval: None,
                user_info: None,
                automatic_refresh_due_at,
                web_page_url: None,
            })
        };
        let paths = [later.clone(), manual.clone(), due.clone()];
        let values = HashMap::from([
            (manual, info(None)),
            (due.clone(), info(Some(50))),
            (later, info(Some(60))),
            (outside, info(Some(1))),
        ]);
        assert_eq!(next_due(&paths, &values, 49), None);
        assert_eq!(next_due(&paths, &values, 61), Some(due.as_path()));
    }
}
