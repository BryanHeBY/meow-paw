//! Create the production AppKit status item without starting a core or changing networking.
#[cfg(target_os = "macos")]
// The production tray is formatted via src/main.rs; avoid resolving other
// platform submodules a second time from this macOS-only path include.
#[rustfmt::skip]
#[path = "../src/tray.rs"]
mod tray;

#[cfg(target_os = "macos")]
fn main() {
    use meow_paw::i18n::Locale;
    use std::time::Duration;
    let locale = Locale::En;
    gpui_kit::application().run(move |cx: &mut gpui_kit::App| {
        gpui_kit::init(cx);
        let signals = tray::start(locale);
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(Duration::from_millis(160))
                .await;
            cx.update(|cx| {
                tray::poll_native(cx, &signals, locale);
                if !signals.ready() {
                    eprintln!("AppKit status item was not created");
                    std::process::exit(1);
                }
                // Keep the same presentation and close readiness contracts alive.
                let (_, _, available) =
                    tray::settings_messages(Some(&tray::SettingsSignals(signals.clone())));
                assert!(available);
                assert!(!signals.take_show());
                assert!(!signals.take_quit());
                assert!(signals.take_destination().is_none());
                println!("verified AppKit status item readiness");
                cx.quit();
            });
        })
        .detach();
    });
}

#[cfg(not(target_os = "macos"))]
fn main() {}
