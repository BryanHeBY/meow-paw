//! Synthetic controls only: no desktop, controller, or profile is started.
use super::{Page, Paw, connection_close_button, open};
use crate::preferences::Preferences;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render, Styled,
    TestAppContext, Window, div,
};
use meow_paw::i18n::Locale;
use std::{cell::RefCell, rc::Rc, sync::Arc};

extern crate gpui_kit as gpui;

struct CloseControls(Rc<RefCell<Vec<String>>>);

struct ConnectionRows(Entity<Paw>);

impl Render for ConnectionRows {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.0.update(cx, |paw, cx| {
            let mut tools = super::PageTools::default();
            let body = paw.connections(window.viewport_size().width, window, &mut tools, cx);
            div()
                .size_full()
                .flex()
                .flex_col()
                .children(tools.toolbar)
                .child(body)
        });
        div().size_full().tab_group().child(rows)
    }
}

#[gpui_kit::test]
fn actual_connection_row_exposes_disabled_labeled_close_without_desktop(cx: &mut TestAppContext) {
    use meow_paw::{
        app::EngineStatus,
        engine::controller::{Connection, Metadata},
    };
    cx.update(gpui_kit::init);
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Connections, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 1234 };
            paw.snapshot.connections = Some(Arc::new(vec![Connection {
                id: "row".into(),
                metadata: Metadata {
                    host: "example.invalid".into(),
                    destination_port: "443".into(),
                    ..Default::default()
                },
                ..Default::default()
            }]));
        });
        let rows = cx.new(|_| ConnectionRows(paw));
        gpui_kit::base::Root::new(rows, window, cx)
    });
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let close = window.find("connection-close:row");
        assert_eq!(close.role(), Some(gpui_kit::Role::Button));
        assert_eq!(close.label(), Some("Close connection: example.invalid:443"));
        assert_eq!(close.disabled(), Some(true));
        window.click("connection-close:row", cx);
    });
}

impl Render for CloseControls {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let count = self.0.clone();
        div()
            .size_full()
            .tab_group()
            .child(connection_close_button(
                crate::view::LIGHT,
                "first",
                "example.invalid:443",
                Locale::En,
                false,
                move |_, _, _| {
                    count.borrow_mut().push("first".to_string());
                },
            ))
            .child(connection_close_button(
                crate::view::LIGHT,
                "disabled",
                "测试.invalid:443",
                Locale::ZhCn,
                true,
                |_, _, _| panic!("disabled action must not run"),
            ))
    }
}

#[gpui_kit::test]
fn close_control_is_labeled_focusable_and_activates_once_per_key(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let count = Rc::new(RefCell::new(Vec::new()));
    let fixture_count = count.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let controls = cx.new(|_| CloseControls(fixture_count));
        gpui_kit::base::Root::new(controls, window, cx)
    });
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let close = window.find("connection-close:first");
        assert_eq!(close.role(), Some(gpui_kit::Role::Button));
        assert_eq!(close.label(), Some("Close connection: example.invalid:443"));
        let disabled = window.find("connection-close:disabled");
        assert_eq!(disabled.role(), Some(gpui_kit::Role::Button));
        assert_eq!(disabled.label(), Some("关闭连接: 测试.invalid:443"));
        assert_eq!(disabled.disabled(), Some(true));

        window.press("tab", cx);
        let focus = window.focused(cx).expect("close receives keyboard focus");
        window.press("enter", cx);
        assert_eq!(&*count.borrow(), &["first"]);
        window.press("tab", cx);
        assert_eq!(window.focused(cx).as_ref(), Some(&focus));
        window.press("space", cx);
        assert_eq!(&*count.borrow(), &["first", "first"]);
        window.click("connection-close:first", cx);
        assert_eq!(&*count.borrow(), &["first", "first", "first"]);
        window.click("connection-close:disabled", cx);
        assert_eq!(&*count.borrow(), &["first", "first", "first"]);
    });
}

#[gpui_kit::test]
fn connection_sort_is_keyboard_accessible_and_details_leave_row_positions_intact(
    cx: &mut TestAppContext,
) {
    use meow_paw::{
        app::EngineStatus,
        engine::controller::{Connection, Metadata},
    };
    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let holder_in = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Connections, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        let row = |host: &str, network: &str, upload| Connection {
            id: "same-controller-id".into(),
            metadata: Metadata {
                host: host.into(),
                network: Some(network.into()),
                ..Default::default()
            },
            upload: Some(upload),
            download: Some(0),
            ..Default::default()
        };
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 1234 };
            paw.snapshot.connections = Some(Arc::new(vec![
                row("Zulu", "tcp", 20),
                row("Alpha", "udp", 10),
            ]));
        });
        holder_in.replace(Some(paw.clone()));
        let rows = cx.new(|_| ConnectionRows(paw));
        gpui_kit::base::Root::new(rows, window, cx)
    });
    let paw = holder.take().unwrap();
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let order = window.find("connection-order");
        assert_eq!(order.role(), Some(gpui_kit::Role::Button));
        assert_eq!(order.label(), Some("Sort: Original order"));
        let first_row = ("connection-list-row", 0usize);
        let selected_row = ("connection-list-row", 1usize);
        assert!(
            window.find(first_row).bounds().origin.y < window.find(selected_row).bounds().origin.y
        );
        let original_position = window.find(selected_row).bounds().origin.y;
        window.click(selected_row, cx);
        window.render_frame(cx);
        assert!(window.find("connection-detail-modal-close").visible());
        assert_eq!(
            window.find(selected_row).bounds().origin.y,
            original_position
        );
        assert!(
            gpui_kit::base::test_support::texts(window)
                .iter()
                .any(|item| item.visible() && item.text() == "Alpha")
        );
        window.press("escape", cx);
        window.simulate_next_frame(cx);
        window.render_frame(cx);

        window.click("connection-order", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(
            paw.read(cx).connection_order,
            super::ConnectionOrder::Destination
        );
        assert!(
            window.find(selected_row).bounds().origin.y < window.find(first_row).bounds().origin.y
        );

        let filter = paw.read(cx).connection_filter.clone();
        filter.update(cx, |input, cx| input.set_value("UDP", window, cx));
        window.render_frame(cx);
        assert!(window.try_find(first_row).is_none());
        assert!(window.try_find(selected_row).is_some());

        filter.update(cx, |input, cx| input.set_value("", window, cx));
        paw.update(cx, |paw, cx| {
            paw.preferences
                .update_connection_table(|t| t.table_mode = true)
                .unwrap();
            cx.notify();
        });
        window.render_frame(cx);
        use crate::preferences::ConnectionColumn;
        let header = ("connection-sort-column", ConnectionColumn::Host as usize);
        assert_eq!(window.find(header).role(), Some(gpui_kit::Role::Button));
        window.click(header, cx);
        window.render_frame(cx);
        assert_eq!(window.find(header).label(), Some("Host · Ascending"));
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(window.find(header).label(), Some("Host · Descending"));
        window.press("space", cx);
        window.render_frame(cx);
        assert_eq!(window.find(header).label(), Some("Host"));
        assert_eq!(paw.read(cx).connection_table_sort, None);
        let detail = ("connection-table-detail", 0usize);
        assert_eq!(window.find(detail).role(), Some(gpui_kit::Role::Button));
        for _ in 0..ConnectionColumn::ALL.len() + 4 {
            window.press("tab", cx);
            if window.find(detail).focused() == Some(true) {
                break;
            }
        }
        assert_eq!(window.find(detail).focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.find("connection-detail-modal-close").visible());
        window.press("escape", cx);
        window.simulate_next_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("connection-detail-modal-close").is_none());
    });
}

#[gpui_kit::test]
fn column_drag_previews_header_and_rows_and_saves_only_on_release(cx: &mut TestAppContext) {
    use crate::preferences::ConnectionColumn;
    use gpui_kit::{MouseButton, point, px, size, test::TestEventExt};
    use meow_paw::{app::EngineStatus, engine::controller::Connection};

    cx.update(gpui_kit::init);
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("preferences.json");
    let mut prefs = Preferences::open(path.clone()).unwrap();
    prefs
        .update_connection_table(|table| {
            table.table_mode = true;
            for col in ConnectionColumn::ALL {
                table.set_visible(
                    col,
                    matches!(col, ConnectionColumn::Host | ConnectionColumn::Process),
                );
            }
        })
        .unwrap();
    let on_disk = || {
        Preferences::open(path.clone())
            .unwrap()
            .connection_table()
            .width(ConnectionColumn::Host)
    };
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Connections, Locale::En),
            false,
            (prefs, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 1234 };
            paw.snapshot.connections = Some(Arc::new(vec![Connection {
                id: "resize-row".into(),
                ..Default::default()
            }]));
        });
        gpui_kit::base::Root::new(paw, window, cx)
    });
    ui.simulate_resize(size(px(1120.), px(738.)));
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let host = ("connection-sort-column", ConnectionColumn::Host as usize);
        let process = ("connection-sort-column", ConnectionColumn::Process as usize);
        let edge = ("connection-resize-column", ConnectionColumn::Host as usize);
        let start = window.find(edge).bounds().center();
        let peer = window.find(process).bounds().left();
        let row_action = window.find("connection-close:resize-row").bounds().left();
        let original = ConnectionColumn::Host.default_width();
        assert_eq!(
            window.find(host).bounds().size.width,
            px(f32::from(original))
        );

        window.pointer_down(start, MouseButton::Left, cx);
        window.pointer_move(start + point(px(12.), px(0.)), Some(MouseButton::Left), cx);
        let outside_header = start + point(px(42.), px(55.));
        window.pointer_move(outside_header, Some(MouseButton::Left), cx);
        assert_eq!(window.find(process).bounds().left(), peer + px(42.));
        assert_eq!(
            window.find("connection-close:resize-row").bounds().left(),
            row_action + px(42.)
        );
        assert_eq!(window.find(host).label(), Some("Host"));
        assert_eq!(on_disk(), original);

        window.pointer_up(outside_header, MouseButton::Left, cx);
        assert_eq!(on_disk(), original + 42);
        assert_eq!(window.find(process).bounds().left(), peer + px(42.));
        for (distance, expected) in [(-250., 64), (500., 480)] {
            let from = window.find(edge).bounds().center();
            window.drag(from, from + point(px(distance), px(0.)), cx);
            assert_eq!(on_disk(), expected);
            assert_eq!(
                window.find(host).bounds().size.width,
                px(f32::from(expected))
            );
        }
        window.click(edge, cx);
        assert_eq!(window.find(host).label(), Some("Host"));
        window.click(host, cx);
        assert_eq!(window.find(host).label(), Some("Host · Ascending"));
    });
}

#[gpui_kit::test]
fn compact_connection_rows_keep_transfer_totals_and_actions_visible(cx: &mut TestAppContext) {
    use gpui_kit::{px, size};
    use meow_paw::{
        app::EngineStatus,
        engine::controller::{Connection, Metadata},
    };

    cx.update(gpui_kit::init);
    let held = Rc::new(RefCell::new(None));
    let state = held.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Connections, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 1234 };
            paw.snapshot.connections = Some(Arc::new(vec![
                Connection {
                    id: "first".into(),
                    download: Some(12_288),
                    upload: None,
                    metadata: Metadata {
                        host: "arbitrarily-long-hostname-that-must-not-expel-row-actions.example.invalid".into(),
                        ..Default::default()
                    },
                    chains: vec!["A very long selection path".into(), "DIRECT".into()],
                    ..Default::default()
                },
                Connection {
                    id: "second".into(),
                    download: None,
                    upload: Some(0),
                    ..Default::default()
                },
            ]));
        });
        state.replace(Some(paw.clone()));
        let rows = cx.new(|_| ConnectionRows(paw));
        gpui_kit::base::Root::new(rows, window, cx)
    });
    let paw = held.take().unwrap();
    for width in [1120., 960., 760., 640., 520.] {
        ui.simulate_resize(size(px(width), px(738.)));
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            let painted = gpui_kit::base::test_support::texts(window);
            for text in ["↓ 12.0 KiB", "↑ —", "↓ —", "↑ 0 B"] {
                assert!(
                    painted
                        .iter()
                        .any(|item| item.visible() && item.text() == text),
                    "missing counter {text} at {width}"
                );
            }
            for index in 0..2usize {
                let row = window.find(("connection-list-row", index));
                assert!(row.bounds().origin.x + row.bounds().size.width <= px(width));
            }
        });
    }
    ui.update(|window, cx| {
        window.click(("connection-list-row", 0usize), cx);
        window.render_frame(cx);
        assert!(window.try_find("connection-detail-modal-close").is_some());
        paw.update(cx, |paw, cx| {
            paw.snapshot.connections = None;
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.try_find(("connection-list-row", 0usize)).is_none());
        assert!(window.try_find("connection-detail-modal-kill").is_none());
    });
}

#[gpui_kit::test]
fn protocol_menu_filters_and_retains_selection_across_tabs_and_widths(cx: &mut TestAppContext) {
    use gpui_kit::{
        MouseButton, px, size,
        test::{TestEventExt, TestQueryExt},
    };
    use meow_paw::{
        app::EngineStatus,
        engine::controller::{Connection, Metadata},
    };
    cx.update(gpui_kit::init);
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Connections, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 1234 };
            paw.snapshot.connections = Some(Arc::new(
                [Some("tCp"), Some("UDP"), None, Some("other")]
                    .iter()
                    .enumerate()
                    .map(|(i, network)| Connection {
                        id: format!("row-{i}"),
                        metadata: Metadata {
                            host: "match.invalid".into(),
                            network: network.map(str::to_owned),
                            ..Default::default()
                        },
                        ..Default::default()
                    })
                    .collect(),
            ));
        });
        let rows = cx.new(|_| ConnectionRows(paw));
        gpui_kit::base::Root::new(rows, window, cx)
    });
    for (width, protocol, shown, hidden) in [
        (520., "Protocol: TCP", 0usize, 1usize),
        (1120., "Protocol: UDP", 1usize, 2usize),
    ] {
        ui.run_until_parked();
        ui.executor()
            .advance_clock(std::time::Duration::from_millis(250));
        ui.simulate_resize(size(px(width), px(738.)));
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            window.click("connection-protocol", cx);
            let option = window.find_by_label(protocol).bounds().center();
            window.pointer_down(option, MouseButton::Left, cx);
            window.pointer_up(option, MouseButton::Left, cx);
            window.render_frame(cx);
            assert_eq!(window.find("connection-protocol").label(), Some(protocol));
            assert!(window.try_find(("connection-list-row", shown)).is_some());
            assert!(window.try_find(("connection-list-row", hidden)).is_none());
            assert!(window.try_find("connections-close-matching").is_none());
            window.click("connections-closed-tab", cx);
            window.render_frame(cx);
            assert_eq!(window.find("connection-protocol").label(), Some(protocol));
            window.click("connections-active-tab", cx);
            window.render_frame(cx);
            assert!(window.try_find(("connection-list-row", shown)).is_some());
        });
    }
}
