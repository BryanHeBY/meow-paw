//! Explicit review of a bounded set of matching active connection lifetimes.
use super::{connection_order::ConnectionListRow, *};
use meow_paw::app::{CLOSE_MATCHING_LIMIT, CloseMatching, CloseMatchingProgress};
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct MatchingReview {
    query: String,
    protocol: ConnectionProtocol,
    command: CloseMatching,
    destinations: Vec<String>,
}

fn matching_scope_is_current(
    active: bool,
    query: &str,
    protocol: ConnectionProtocol,
    reviewed_query: &str,
    reviewed_protocol: ConnectionProtocol,
) -> bool {
    active && !query.is_empty() && query == reviewed_query && protocol == reviewed_protocol
}

impl Paw {
    fn can_confirm_matching(&self, review: &MatchingReview, cx: &App) -> bool {
        matching_scope_is_current(
            self.page == Page::Connections && !self.closed_connections_open && !self.quit_pending(),
            &self
                .connection_filter
                .read(cx)
                .value()
                .trim()
                .to_lowercase(),
            self.connection_protocol,
            &review.query,
            review.protocol,
        ) && self
            .snapshot
            .can_confirm_matching_connections(&review.command)
    }

    pub(super) fn expire_matching_review(&mut self, cx: &App) {
        if self
            .connection_close_review
            .as_ref()
            .is_some_and(|review| !self.can_confirm_matching(review, cx))
        {
            self.connection_close_review = None;
        }
    }

    pub(super) fn matching_close_action(
        &self,
        query: &str,
        results: &[ConnectionListRow<'_>],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let palette = self.content_palette();
        if self.closed_connections_open || query.is_empty() || results.is_empty() {
            return None;
        }
        if results.len() > CLOSE_MATCHING_LIMIT {
            return Some(
                div()
                    .id("connections-close-matching-limit")
                    .test_support()
                    .text_xs()
                    .text_color(rgb(palette.muted))
                    .child(self.locale.close_matching_limit(CLOSE_MATCHING_LIMIT))
                    .into_any_element(),
            );
        }
        let command = self
            .snapshot
            .review_matching_connections(results.iter().map(|row| row.connection));
        let pending = self.snapshot.close_matching == Some(CloseMatchingProgress::Running);
        let review = command.map(|command| MatchingReview {
            query: query.to_owned(),
            protocol: self.connection_protocol,
            command,
            destinations: results.iter().map(|row| row.destination.clone()).collect(),
        });
        let can_review = review.is_some() && self.desktop.is_some() && !self.quit_pending();
        let label = if pending {
            Message::CloseMatchingPending
        } else if can_review {
            Message::CloseMatchingReview
        } else {
            Message::CloseMatchingUnavailable
        };
        Some(
            semantic_secondary_button(
                palette,
                "connections-close-matching",
                self.locale.message(label),
            )
            .flex_shrink_0()
            .track_focus(&self.connection_close_review_focus)
            .aria_expanded(self.connection_close_review.is_some())
            .disabled(!can_review || self.connection_close_review.is_some())
            .on_click(cx.listener(move |this, event, window, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    cx.stop_propagation();
                }
                if let Some(review) = &review
                    && this.connection_close_review.is_none()
                    && this.can_confirm_matching(review, cx)
                    && this.desktop.as_ref().is_some_and(|desktop| {
                        desktop
                            .snapshot()
                            .can_confirm_matching_connections(&review.command)
                    })
                {
                    this.connection_close_review = Some(Arc::new(review.clone()));
                    this.connection_close_cancel_focus.focus(window, cx);
                    cx.notify();
                }
            }))
            .into_any_element(),
        )
    }

    pub(super) fn matching_close_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let palette = self.content_palette();
        if self.closed_connections_open {
            return None;
        }
        let Some(review) = self.connection_close_review.as_ref() else {
            let CloseMatchingProgress::Finished(report) = self.snapshot.close_matching? else {
                return None;
            };
            return Some(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(self.locale.close_matching_report(
                        report.accepted,
                        report.gone,
                        report.failed,
                        report.unattempted,
                    ))
                    .into_any_element(),
            );
        };
        let receipt = Arc::clone(review);
        let cancel = semantic_secondary_button(
            palette,
            "connections-close-matching-cancel",
            self.locale.message(Message::CloseMatchingCancel),
        )
        .track_focus(&self.connection_close_cancel_focus)
        .on_click(cx.listener(|this, event, window, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                cx.stop_propagation();
            }
            this.dismiss_matching_review(window, cx);
        }));
        let confirm = semantic_secondary_button(
            palette,
            "connections-close-matching-confirm",
            self.locale.message(Message::CloseMatchingConfirm),
        )
        .text_color(rgb(palette.error))
        .on_click(cx.listener(move |this, event, window, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                cx.stop_propagation();
            }
            // A previously rendered confirmation, or a repeated click,
            // must never carry consent from a different review.
            if this
                .connection_close_review
                .as_ref()
                .is_some_and(|open| Arc::ptr_eq(open, &receipt))
            {
                this.dismiss_matching_review(window, cx);
                if this.can_confirm_matching(&receipt, cx)
                    && let Some(desktop) = &this.desktop
                {
                    this.error = desktop
                        .close_matching_connections(receipt.command.clone())
                        .err()
                        .map(|error| error.to_string());
                }
                cx.notify();
            }
        }));
        Some(
            div()
                .id("connections-close-matching-panel")
                .test_support()
                .rounded_md()
                .border_1()
                .border_color(rgb(palette.line))
                .bg(rgb(palette.surface))
                .p_3()
                .flex()
                .flex_col()
                .gap_2()
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
                        cx.stop_propagation();
                        this.dismiss_matching_review(window, cx);
                    }
                }))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.locale.close_matching_count(review.destinations.len())),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::CloseMatchingScope)),
                )
                .child(
                    div().text_xs().text_color(rgb(palette.text)).children(
                        review
                            .destinations
                            .iter()
                            .map(|name| div().min_w_0().truncate().child(name.clone())),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(cancel)
                        .child(confirm),
                )
                .into_any_element(),
        )
    }

    fn dismiss_matching_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.connection_close_review = None;
        self.connection_close_review_focus.focus(window, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{ConnectionProtocol, matching_scope_is_current};

    #[test]
    fn review_scope_requires_same_active_nonblank_query_and_protocol() {
        let current = |active, query, protocol| {
            matching_scope_is_current(active, query, protocol, "example", ConnectionProtocol::Tcp)
        };
        assert!(current(true, "example", ConnectionProtocol::Tcp));
        assert!(!current(false, "example", ConnectionProtocol::Tcp));
        assert!(!current(true, "", ConnectionProtocol::Tcp));
        assert!(!current(true, "other", ConnectionProtocol::Tcp));
        assert!(!current(true, "example", ConnectionProtocol::All));
        assert!(!current(true, "example", ConnectionProtocol::Udp));
    }
}
