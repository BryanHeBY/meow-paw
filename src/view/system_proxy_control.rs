//! Home and Settings reuse the same explicit desktop proxy operations.
use super::*;
use meow_paw::app::{EngineStatus, ProxyState, Snapshot};
use meow_paw::system_proxy::Consent;
use std::num::NonZeroU16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct EnableTicket {
    epoch: u64,
    mixed_port: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Action {
    Enable(EnableTicket),
    DisableOwned(NonZeroU16),
    Recover,
    Refresh,
}

impl Action {
    pub(super) fn message(self) -> Message {
        match self {
            Self::Enable(_) => Message::SystemProxyEnable,
            Self::DisableOwned(_) => Message::SystemProxyDisable,
            Self::Recover => Message::SystemProxyRestore,
            Self::Refresh => Message::SystemProxyRefresh,
        }
    }
}

fn available(snapshot: &Snapshot, page: Page, quitting: bool) -> Option<Action> {
    if quitting || (page == Page::Overview && snapshot.system_proxy_error.is_some()) {
        return None;
    }
    match snapshot.system_proxy {
        ProxyState::Off => match snapshot.engine {
            EngineStatus::Running { mixed_port } if !snapshot.apply_pending() => {
                Some(Action::Enable(EnableTicket {
                    epoch: snapshot.probe_epoch,
                    mixed_port,
                }))
            }
            _ => None,
        },
        ProxyState::On(port) => Some(Action::DisableOwned(port)),
        ProxyState::Recovery if page == Page::Settings => Some(Action::Recover),
        ProxyState::Blocked if page == Page::Settings => Some(Action::Refresh),
        _ => None,
    }
}

impl Paw {
    pub(super) fn visible_proxy_state(&self) -> ProxyState {
        self.desktop
            .as_ref()
            .map_or(ProxyState::Unavailable, |_| self.snapshot.system_proxy)
    }

    fn proxy_action(&self, page: Page) -> Option<Action> {
        self.desktop.as_ref()?;
        available(&self.snapshot, page, self.quit_pending())
    }

    pub(super) fn settings_proxy_action(&self) -> Option<Action> {
        self.proxy_action(Page::Settings)
    }

    fn fresh_proxy_action(&self, page: Page) -> Option<Action> {
        let desktop = self.desktop.as_ref()?;
        (self.page == page)
            .then(|| available(&desktop.snapshot(), page, self.quit_pending()))
            .flatten()
    }

    // Enabling on Home reaches this only after the second, explicit consent.
    // The existing owner worker still independently checks the loopback socket,
    // snapshots desktop settings and enforces compare-and-restore.
    pub(super) fn dispatch_system_proxy(
        &mut self,
        action: Action,
        page: Page,
        cx: &mut Context<Self>,
    ) {
        if self.fresh_proxy_action(page) != Some(action) {
            return;
        }
        let Some(desktop) = &self.desktop else {
            return;
        };
        let result = match action {
            Action::Enable(_) => desktop.enable_system_proxy(Consent::GrantedByUser),
            Action::DisableOwned(_) | Action::Recover => desktop.restore_system_proxy(),
            Action::Refresh => desktop.refresh_system_proxy(),
        };
        if let Err(error) = result {
            self.snapshot.system_proxy_error = Some(error.to_string());
        }
        cx.notify();
    }

    pub(super) fn expire_home_proxy_review(&mut self) {
        if let Some(ticket) = self.home_proxy_review
            && (self.page != Page::Overview
                || self.proxy_action(Page::Overview) != Some(Action::Enable(ticket)))
        {
            self.home_proxy_review = None;
        }
    }

    pub(super) fn home_proxy_control(&self, review: Message, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.content_palette();
        match self.proxy_action(Page::Overview) {
            Some(Action::Enable(ticket)) => semantic_secondary_button(
                palette,
                "home-system-proxy-enable",
                self.locale.message(Message::SystemProxyReviewEnable),
            )
            .aria_expanded(self.home_proxy_review == Some(ticket))
            .track_focus(&self.home_proxy_action_focus)
            .on_click(cx.listener(move |paw, event, window, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    cx.stop_propagation();
                }
                if paw.fresh_proxy_action(Page::Overview) == Some(Action::Enable(ticket)) {
                    paw.home_proxy_review = Some(ticket);
                    paw.home_proxy_cancel_focus.focus(window, cx);
                    cx.notify();
                }
            }))
            .into_any_element(),
            Some(action @ Action::DisableOwned(_)) => semantic_secondary_button(
                palette,
                "home-system-proxy-disable",
                self.locale.message(action.message()),
            )
            .on_click(cx.listener(move |paw, event, _, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    cx.stop_propagation();
                }
                paw.dispatch_system_proxy(action, Page::Overview, cx);
            }))
            .into_any_element(),
            _ => subscription_button(
                "home-proxy-settings",
                self.locale.message(review),
                false,
                cx,
            )
            .on_click(cx.listener(|paw, _, _, cx| {
                paw.navigate_to(Page::Settings);
                cx.notify();
            }))
            .into_any_element(),
        }
    }

    pub(super) fn home_proxy_consent_panel(&self, cx: &mut Context<Self>) -> Option<Div> {
        let palette = self.content_palette();
        let ticket = self.home_proxy_review?;
        let cancel = semantic_secondary_button(
            palette,
            "home-system-proxy-cancel",
            self.locale.message(Message::SystemProxyCancelEnable),
        )
        .track_focus(&self.home_proxy_cancel_focus)
        .on_click(cx.listener(|paw, event, window, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                cx.stop_propagation();
            }
            paw.dismiss_home_proxy_review(window, cx);
        }));
        let confirm = subscription_button(
            "home-system-proxy-confirm",
            self.locale.message(Message::SystemProxyConfirmEnable),
            true,
            cx,
        )
        .on_click(cx.listener(move |paw, _, _, cx| {
            // A rendered or repeated click never outlives this confirmation.
            if paw.home_proxy_review.take() == Some(ticket) {
                paw.dispatch_system_proxy(Action::Enable(ticket), Page::Overview, cx);
            }
            cx.notify();
        }));

        Some(
            div().mt_2().child(
                div()
                    .id("home-system-proxy-consent")
                    .test_support()
                    .rounded_md()
                    .bg(rgb(palette.canvas))
                    .px_2()
                    .py_2()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .on_key_down(cx.listener(|paw, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified()
                        {
                            cx.stop_propagation();
                            paw.dismiss_home_proxy_review(window, cx);
                        }
                    }))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(palette.muted))
                            .child(self.locale.message(Message::SystemProxyConsentPrompt)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(cancel)
                            .child(confirm),
                    ),
            ),
        )
    }

    fn dismiss_home_proxy_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.home_proxy_review = None;
        self.home_proxy_action_focus.focus(window, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Action, EnableTicket, EngineStatus, NonZeroU16, Page, ProxyState, Snapshot, available,
    };

    #[test]
    fn home_proxy_commands_require_current_session_and_do_not_offer_recovery() {
        let mut snapshot = Snapshot::default();
        snapshot.system_proxy = ProxyState::Off;
        assert_eq!(available(&snapshot, Page::Overview, false), None);
        snapshot.engine = EngineStatus::Running { mixed_port: 18000 };
        snapshot.probe_epoch = 7;
        let ticket = EnableTicket {
            epoch: 7,
            mixed_port: 18000,
        };
        assert_eq!(
            available(&snapshot, Page::Overview, false),
            Some(Action::Enable(ticket))
        );
        snapshot.probe_epoch = 8;
        assert_ne!(
            available(&snapshot, Page::Overview, false),
            Some(Action::Enable(ticket))
        );
        snapshot.applying_profile = Some("applying.yaml".into());
        assert_eq!(available(&snapshot, Page::Overview, false), None);
        snapshot.applying_profile = None;
        assert_eq!(available(&snapshot, Page::Overview, true), None);
        snapshot.system_proxy_error = Some("unconfirmed".into());
        assert_eq!(available(&snapshot, Page::Overview, false), None);
        snapshot.system_proxy_error = None;
        let port = NonZeroU16::new(18000).unwrap();
        snapshot.system_proxy = ProxyState::On(port);
        assert_eq!(
            available(&snapshot, Page::Overview, false),
            Some(Action::DisableOwned(port))
        );
        snapshot.system_proxy = ProxyState::Recovery;
        assert_eq!(available(&snapshot, Page::Overview, false), None);
        assert_eq!(
            available(&snapshot, Page::Settings, false),
            Some(Action::Recover)
        );
        snapshot.system_proxy = ProxyState::Blocked;
        assert_eq!(available(&snapshot, Page::Overview, false), None);
        assert_eq!(
            available(&snapshot, Page::Settings, false),
            Some(Action::Refresh)
        );
        snapshot.system_proxy = ProxyState::Unavailable;
        assert_eq!(available(&snapshot, Page::Overview, false), None);
        assert_eq!(available(&snapshot, Page::Settings, false), None);
    }
}
