use super::control;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render, Styled,
    TestAppContext, Window, div,
};
use meow_paw::app::{EngineStatus, Snapshot};
use meow_paw::engine::controller::RuleProviderStatus;
use meow_paw::i18n::Locale;
use std::{cell::RefCell, rc::Rc, sync::Arc};

extern crate gpui_kit as gpui;

struct Controls(Rc<RefCell<Vec<usize>>>);

impl Render for Controls {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let providers = [
            ("remote", "HTTP"),
            ("local", "File"),
            ("inline", "Inline"),
            ("unknown", ""),
            ("unowned", "HTTP"),
        ];
        let mut snapshot = Snapshot::default();
        snapshot.engine = EngineStatus::Running { mixed_port: 7890 };
        snapshot.rule_providers = Some(Arc::new(
            providers
                .iter()
                .map(|(name, kind)| {
                    let row: RuleProviderStatus = serde_json::from_value(serde_json::json!({
                        "vehicleType": kind
                    }))
                    .unwrap();
                    ((*name).to_owned(), row)
                })
                .collect(),
        ));
        div().size_full().tab_group().flex().flex_col().children(
            providers.into_iter().enumerate().map(|(index, (name, _))| {
                let activation = self.0.clone();
                let locale = if index == 1 { Locale::ZhCn } else { Locale::En };
                control(
                    crate::view::LIGHT,
                    &snapshot,
                    name != "unowned",
                    locale,
                    name,
                    name,
                    index,
                )
                .on_click(move |_, _, _| activation.borrow_mut().push(index))
            }),
        )
    }
}

#[gpui_kit::test]
fn rule_set_refresh_affordance_admits_only_owned_http_and_file(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let done = Rc::new(RefCell::new(Vec::new()));
    let counter = done.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let controls = cx.new(|_| Controls(counter));
        gpui_kit::base::Root::new(controls, window, cx)
    });
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        for (i, expected) in [
            "Refresh rule set: remote",
            "刷新规则集: local",
            "Refresh rule set: inline",
            "Refresh rule set: unknown",
            "Refresh rule set: unowned",
        ]
        .into_iter()
        .enumerate()
        {
            let button = window.find(("rule-set-refresh", i));
            assert_eq!(button.role(), Some(gpui_kit::Role::Button));
            assert_eq!(button.label(), Some(expected));
            // GPUI emits disabled state only for inert controls.
            assert_eq!(button.disabled(), (i >= 2).then_some(true));
        }
        for index in 0..5usize {
            window.click(("rule-set-refresh", index), cx);
        }
        assert_eq!(*done.borrow(), [0, 1]);
    });
}
