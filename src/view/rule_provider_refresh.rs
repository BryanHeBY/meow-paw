//! The Rule sets view owns the refresh affordance, not controller admission.
use super::*;
use meow_paw::app::{RuleProviderRefresh, RuleProviderRefreshOutcome};

fn refresh_label(locale: Locale, busy: bool) -> &'static str {
    match (locale, busy) {
        (Locale::En, false) => "Refresh rule set",
        (Locale::En, true) => "Refreshing rule set…",
        (Locale::ZhCn, false) => "刷新规则集",
        (Locale::ZhCn, true) => "正在刷新规则集…",
    }
}

fn refresh_outcome(locale: Locale, outcome: RuleProviderRefreshOutcome) -> &'static str {
    use RuleProviderRefreshOutcome::{Failed, Missing, Rejected, Uncertain, Updated};
    match (locale, outcome) {
        (Locale::En, Updated) => "Rule set refreshed.",
        (Locale::En, Missing) => "Rule set is no longer available.",
        (Locale::En, Rejected) => "Refresh rejected. The last valid rules are unchanged.",
        (Locale::En, Uncertain) => {
            "Refresh could not be confirmed. Restart the managed session before trying again."
        }
        (Locale::En, Failed) => "Could not start the rule set refresh.",
        (Locale::ZhCn, Updated) => "规则集已刷新。",
        (Locale::ZhCn, Missing) => "该规则集已不可用。",
        (Locale::ZhCn, Rejected) => "刷新被拒绝，仍保留上次有效的规则。",
        (Locale::ZhCn, Uncertain) => "无法确认刷新结果。请重启托管会话后重试。",
        (Locale::ZhCn, Failed) => "无法启动规则集刷新。",
    }
}

fn control(
    palette: Palette,
    snapshot: &meow_paw::app::Snapshot,
    owned: bool,
    locale: Locale,
    name: &str,
    display_name: &str,
    index: usize,
) -> SemanticButton {
    let busy = matches!(
        &snapshot.rule_provider_refresh,
        RuleProviderRefresh::Queued(request) | RuleProviderRefresh::Running(request)
            if request.name == name
    );
    let label = refresh_label(locale, busy);
    semantic_secondary_button(palette, ("rule-set-refresh", index), label)
        .accessibility_label(format!("{label}: {display_name}"))
        .text_xs()
        .disabled(!owned || !snapshot.can_refresh_rule_provider(snapshot.probe_epoch, name))
}

impl Paw {
    pub(super) fn rule_set_refresh(
        &self,
        name: &str,
        label: &str,
        index: usize,
        cx: &mut Context<Self>,
    ) -> SemanticButton {
        let palette = self.content_palette();
        let epoch = self.snapshot.probe_epoch;
        let name_owned = name.to_owned();
        control(
            palette,
            &self.snapshot,
            self.desktop.is_some(),
            self.locale,
            name,
            label,
            index,
        )
        .on_click(cx.listener(move |this, event, _, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                cx.stop_propagation();
            }
            if this.page == Page::Rules
                && this.rule_sets_open
                && let Some(desktop) = &this.desktop
            {
                this.error = desktop
                    .refresh_rule_provider(epoch, &name_owned)
                    .err()
                    .map(|e| e.to_string());
                cx.notify();
            }
        }))
    }

    pub(super) fn rule_set_refresh_feedback(&self, name: &str) -> Option<Div> {
        let palette = self.content_palette();
        let RuleProviderRefresh::Finished(request, outcome) = &self.snapshot.rule_provider_refresh
        else {
            return None;
        };
        if request.name != name {
            return None;
        }
        let color = if *outcome == RuleProviderRefreshOutcome::Updated {
            palette.muted
        } else {
            palette.error
        };
        Some(
            div()
                .text_xs()
                .text_color(rgb(color))
                .child(refresh_outcome(self.locale, *outcome)),
        )
    }
}

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
#[path = "rule_provider_refresh_ui_tests.rs"]
mod ui_tests;
