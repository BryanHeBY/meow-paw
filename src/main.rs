use gpui_kit::{
    AnyWindowHandle, App, Application, Bounds, QuitMode, WindowBounds, WindowOptions, px, size,
};
use meow_paw::i18n::{Locale, Message, system_locale};
use std::path::PathBuf;
use std::{
    cell::Cell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

mod brand;
mod package_version;
mod preferences;
mod tray;
mod view;

fn main() {
    let mut args = std::env::args_os().skip(1).peekable();
    #[cfg(target_os = "macos")]
    if args
        .peek()
        .is_some_and(|arg| arg == meow_paw::engine::session::SUPERVISOR_ARG)
    {
        args.next();
        let code = meow_paw::engine::session::run_supervisor(args).unwrap_or(1);
        std::process::exit(code);
    }
    let mut profile = None;
    let mut page = view::Page::Overview;
    let mut explicit_page = false;
    let mut start = None;
    let mut remember = true;
    let mut use_tray = true;
    let mut silent_cli = false;
    let mut dark_preview = false;
    let mut locale_override = None;
    let mut mixed_port = None;
    #[cfg(feature = "visual-test")]
    let mut screenshot = None;
    #[cfg(feature = "visual-test")]
    let mut proxy_fixture = false;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--profile") => profile = args.next().map(PathBuf::from),
            Some("--page") => {
                if let Some(name) = args.next()
                    && let Some(parsed) = view::Page::from_name(&name.to_string_lossy())
                {
                    page = parsed;
                    explicit_page = true;
                }
            }
            Some("--locale") => {
                let value = args.next().filter(|value| {
                    !value.is_empty() && !value.to_string_lossy().starts_with("--")
                });
                let Some(value) = value else {
                    eprintln!("--locale requires a locale value");
                    std::process::exit(2);
                };
                locale_override = Some(value.to_string_lossy().into_owned());
            }
            Some("--mixed-port") => {
                mixed_port = args
                    .next()
                    .and_then(|value| value.to_str()?.parse::<std::num::NonZeroU16>().ok());
                if mixed_port.is_none() {
                    eprintln!("--mixed-port requires a port from 1 to 65535");
                    std::process::exit(2);
                }
            }
            Some("--version") => {
                println!("{}", package_version::version());
                return;
            }
            Some("--start") => start = Some(true),
            Some("--no-start") => start = Some(false),
            Some("--dark-preview") => dark_preview = true,
            Some("--no-tray") => use_tray = false,
            Some("--silent") => silent_cli = true,
            Some("--no-preferences") => remember = false,
            #[cfg(feature = "visual-test")]
            Some("--screenshot") => screenshot = args.next().map(PathBuf::from),
            #[cfg(feature = "visual-test")]
            Some("--fixture-proxies") => proxy_fixture = true,
            _ => {
                eprintln!(
                    "Usage: meow-paw [--profile FILE] [--mixed-port PORT] [--start | --no-start] [--page PAGE] [--locale LOCALE] [--silent] [--no-preferences] [--no-tray] [--dark-preview] [--version]"
                );
                std::process::exit(2);
            }
        }
    }
    let binary = std::env::var_os("MEOW_BIN").map(PathBuf::from);
    #[cfg(feature = "visual-test")]
    let capturing = screenshot.is_some();
    #[cfg(not(feature = "visual-test"))]
    let capturing = false;
    #[cfg(feature = "visual-test")]
    if proxy_fixture
        && (!capturing
            || page != view::Page::Proxies
            || binary.is_some()
            || start == Some(true)
            || profile.is_some())
    {
        eprintln!(
            "--fixture-proxies requires --page proxies --screenshot FILE and no engine, profile, or --start"
        );
        std::process::exit(2);
    }
    #[cfg(not(feature = "visual-test"))]
    let proxy_fixture = false;
    if capturing {
        use_tray = false;
    }
    let (mut prefs, warning) =
        preferences::Preferences::discover(preferences_enabled(remember, capturing));
    if !explicit_page
        && let Some(saved_page) = prefs.default_start_page().and_then(view::Page::from_name)
    {
        page = saved_page;
    }
    prefs.set_mixed_port_override(mixed_port);
    let silent_launch = (silent_cli || prefs.silent_start()) && use_tray && !capturing;
    let locale = select_locale(
        &prefs,
        locale_override.as_deref(),
        system_locale().as_deref(),
    );
    let explicit_profile = profile.is_some();
    let (binary, profile) = prefs.resolve(binary, profile);
    let binary = if proxy_fixture {
        None
    } else {
        binary.or_else(bundled_engine)
    };
    let start = should_start_engine(
        start,
        capturing,
        explicit_profile,
        binary.is_some(),
        profile.is_some(),
    );
    let app: Application = gpui_kit::application().with_assets(brand::PawAssets);
    app.run(move |cx: &mut App| {
        gpui_kit::init(cx);
        // Every last-window close is decided by our native pre-close hook.
        // GPUI must not independently abandon the worker while it verifies
        // or restores desktop proxy ownership.
        cx.set_quit_mode(QuitMode::Explicit);
        let tray = use_tray.then(|| tray::start(locale));
        if let Some(signals) = &tray {
            cx.set_global(tray::SettingsSignals(Arc::clone(signals)));
        }
        let initial_tray = tray.clone();
        let (_handle, paw) = gpui_kit::open_window(
            window_options_with_show(cx, !silent_launch),
            cx,
            move |window, cx| {
                window.set_window_title(locale.message(Message::AppTitle));
                let paw = view::open(
                    binary,
                    profile,
                    (page, locale),
                    start,
                    (prefs, warning),
                    window,
                    cx,
                );
                paw.update(cx, |paw, cx| paw.set_dark_preview(dark_preview, cx));
                install_close_guard(window, cx, &paw, initial_tray);
                #[cfg(feature = "visual-test")]
                if proxy_fixture {
                    view::seed_proxy_fixture(&paw, cx);
                }
                paw
            },
        )
        .expect("could not open Meow Paw");
        let initial_visible = if silent_launch {
            // Keep Paw alive in tray mode without showing a window on screen;
            // tray activation opens a fresh visible window cleanly on all platforms.
            let _ = _handle.update(cx, |_, window, _| window.remove_window());
            paw.update(cx, |view, _| view.set_window_visible(false));
            None
        } else {
            cx.activate(true);
            Some(_handle)
        };
        if let Some(tray) = tray {
            retain_when_tray_is_ready(initial_visible, silent_launch, paw, tray, cx);
        }
        #[cfg(feature = "visual-test")]
        if let Some(path) = screenshot {
            cx.spawn(async move |cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(1_400))
                    .await;
                let rendered = _handle.update(cx, |_, window, _| {
                    window
                        .render_to_image()
                        .and_then(|image| image.save(&path).map_err(Into::into))
                });
                if !matches!(rendered, Ok(Ok(()))) {
                    eprintln!("Paw visual capture failed: {rendered:?}");
                    std::process::exit(1);
                }
                cx.update(|app| app.quit());
            })
            .detach();
        }
    });
}

/// A remembered selection resumes at normal startup; explicit preview files
/// are inert unless requested, and the command line can always opt out.
fn should_start_engine(
    start_override: Option<bool>,
    capturing: bool,
    explicit_profile: bool,
    has_binary: bool,
    has_profile: bool,
) -> bool {
    start_override.unwrap_or(!capturing && !explicit_profile && has_binary && has_profile)
}

#[cfg(test)]
#[test]
fn startup_resumes_only_remembered_profiles_unless_requested() {
    assert!(should_start_engine(None, false, false, true, true));
    assert!(!should_start_engine(Some(false), false, false, true, true));
    assert!(!should_start_engine(None, false, true, true, true));
    assert!(!should_start_engine(None, true, false, true, true));
    assert!(!should_start_engine(None, false, false, false, true));
    assert!(!should_start_engine(None, false, false, true, false));
    assert!(should_start_engine(Some(true), true, true, true, true));
}

fn preferences_enabled(remember: bool, capturing: bool) -> bool {
    remember && !capturing
}

fn select_locale(
    prefs: &preferences::Preferences,
    cli: Option<&str>,
    system: Option<&str>,
) -> Locale {
    Locale::select(cli.or(prefs.language().locale_name()), system)
}

fn bundled_engine() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    engine_beside(&exe)
}

fn engine_beside(exe: &std::path::Path) -> Option<PathBuf> {
    let name = if cfg!(windows) { "meow.exe" } else { "meow" };
    let path = exe.parent()?.join(name);
    path.is_file().then_some(path)
}

fn window_options(cx: &mut App) -> WindowOptions {
    window_options_with_show(cx, true)
}

fn window_options_with_show(cx: &mut App, show: bool) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(1120.), px(738.)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(640.), px(480.))),
        focus: show,
        show,
        ..Default::default()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum NativeClose {
    HideToTray,
    BeginCleanQuit,
    KeepWindow,
}

fn native_close(tray_ready: bool, quit_pending: bool) -> NativeClose {
    if quit_pending {
        NativeClose::KeepWindow
    } else if tray_ready {
        NativeClose::HideToTray
    } else {
        NativeClose::BeginCleanQuit
    }
}

fn install_close_guard(
    window: &gpui_kit::Window,
    app: &App,
    paw: &gpui_kit::Entity<view::Paw>,
    tray: Option<Arc<tray::Signals>>,
) {
    let weak = paw.downgrade();
    window.on_window_should_close(app, move |_, app| {
        let Some(paw) = weak.upgrade() else {
            return false;
        };
        match native_close(
            tray.as_ref().is_some_and(|tray| tray.ready()),
            paw.read(app).quit_pending(),
        ) {
            NativeClose::HideToTray => true,
            NativeClose::KeepWindow => false,
            NativeClose::BeginCleanQuit => {
                // Return the veto to the native window first. If restoration
                // fails, the unchanged window can show the recovery controls.
                app.defer(move |app| paw.update(app, |view, cx| view.request_quit(cx)));
                false
            }
        }
    });
}

// The window slot is updated only after opening succeeds. Every request in a
// poll shares this path, so a successful reopen is reused by later requests.
fn activate_or_reopen<H: Copy, C>(
    visible: &Cell<Option<H>>,
    context: &mut C,
    activate: impl FnOnce(H, &mut C) -> bool,
    open: impl FnOnce(&mut C) -> Option<H>,
) -> bool {
    if visible
        .get()
        .is_some_and(|handle| activate(handle, context))
    {
        return true;
    }
    if let Some(handle) = open(context) {
        visible.set(Some(handle));
        true
    } else {
        visible.set(None);
        false
    }
}

fn update_pending_destination(
    pending: &mut Option<tray::Destination>,
    incoming: Option<tray::Destination>,
    quitting: bool,
) {
    if quitting {
        *pending = None;
    } else if incoming.is_some() {
        *pending = incoming;
    }
}

fn retain_when_tray_is_ready(
    initial: Option<AnyWindowHandle>,
    silent_launch: bool,
    paw: gpui_kit::Entity<view::Paw>,
    signals: Arc<tray::Signals>,
    cx: &mut App,
) {
    let visible = Rc::new(Cell::new(initial));
    let closed = visible.clone();
    let closed_paw = paw.downgrade();
    let observer = cx.on_window_closed(move |cx, id| {
        if closed.get().is_some_and(|handle| handle.window_id() == id) {
            closed.set(None);
            if let Some(paw) = closed_paw.upgrade() {
                paw.update(cx, |view, _| view.set_window_visible(false));
            }
        }
    });
    // Give the tray backend a brief startup window during silent launch before
    // falling back to showing the main window if no tray host is available.
    let mut retry_reopen = if silent_launch {
        Instant::now() + Duration::from_secs(3)
    } else {
        Instant::now()
    };
    let mut observed_tray = None;
    let mut pending_destination = None;
    cx.spawn(async move |cx| {
        let _observer = observer;
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(160))
                .await;
            cx.update(|cx| {
                let live_locale = signals.locale();
                tray::poll_native(cx, &signals, live_locale);
                let quit = signals.take_quit();
                let available = signals.ready();
                // Settings reads the same atomic bit as the native close guard.
                if observed_tray != Some(available) {
                    observed_tray = Some(available);
                    paw.update(cx, |_, cx| cx.notify());
                }
                if !quit && let Some(request) = signals.take_mode_request() {
                    paw.update(cx, |view, cx| view.set_mode_from_tray(request, cx));
                }
                if !quit && let Some(command) = signals.take_command() {
                    paw.update(cx, |view, cx| view.handle_tray_command(command, cx));
                }
                let show = signals.take_show();
                // Quit is independent of the navigation mailbox and wins this
                // tick, including when a previous reopen needs a retry.
                let quitting = quit || paw.read(cx).quit_pending();
                update_pending_destination(
                    &mut pending_destination,
                    signals.take_destination(),
                    quitting,
                );
                let should_show = !quitting
                    && ((show && available)
                        || (pending_destination.is_some()
                            && (visible.get().is_some() || Instant::now() >= retry_reopen)));
                // The tray may disappear after the close callback checked
                // it but before our next poll. Reopen our controls regardless
                // of whether this timer had previously observed availability.
                let restore =
                    !available && visible.get().is_none() && Instant::now() >= retry_reopen;
                if should_show || restore || (quit && visible.get().is_none()) {
                    let activated = activate_or_reopen(
                        &visible,
                        cx,
                        |handle, cx| {
                            handle
                                .update(cx, |_, window, _| window.activate_window())
                                .is_ok()
                        },
                        |cx| {
                            let result =
                                gpui_kit::open_window(window_options(cx), cx, |window, cx| {
                                    window.set_window_title(live_locale.message(Message::AppTitle));
                                    view::rebind_window(&paw, window, cx);
                                    install_close_guard(
                                        window,
                                        cx,
                                        &paw,
                                        Some(Arc::clone(&signals)),
                                    );
                                    paw.clone()
                                });
                            result.ok().map(|(handle, _)| {
                                cx.activate(true);
                                handle
                            })
                        },
                    );
                    if activated {
                        paw.update(cx, |view, _| view.set_window_visible(true));
                    } else if restore || pending_destination.is_some() {
                        // Retain the process/listener while there is no
                        // control surface; retry instead of force quitting.
                        retry_reopen = Instant::now() + Duration::from_secs(1);
                    }
                }
                if let Some(destination) = pending_destination {
                    let page = match destination {
                        tray::Destination::Proxies => view::Page::Proxies,
                        tray::Destination::Profiles => view::Page::Profiles,
                        tray::Destination::Settings => view::Page::Settings,
                    };
                    if visible.get().is_some_and(|handle| {
                        handle
                            .update(cx, |_, window, cx| {
                                paw.update(cx, |view, cx| {
                                    view.navigate_from_tray(page, window, cx)
                                });
                            })
                            .is_ok()
                    }) {
                        pending_destination = None;
                    }
                }
                if quit {
                    paw.update(cx, |view, cx| view.request_quit(cx));
                }
            });
        }
    })
    .detach();
}

#[cfg(test)]
mod bundled_tests {
    use super::*;
    use preferences::LanguagePreference;

    #[test]
    fn tray_reopen_is_singleton_and_retries_failed_open() {
        let visible = Cell::new(None);
        let mut opens = 0;
        assert!(!activate_or_reopen(
            &visible,
            &mut opens,
            |_, _| true,
            |count| {
                *count += 1;
                None::<u8>
            }
        ));
        assert!(activate_or_reopen(
            &visible,
            &mut opens,
            |_, _| true,
            |count| {
                *count += 1;
                Some(7)
            }
        ));
        for _ in 0..3 {
            assert!(activate_or_reopen(
                &visible,
                &mut opens,
                |handle, _| handle == 7,
                |_| { panic!("existing window must be reused") }
            ));
        }
        assert_eq!(visible.get(), Some(7));
        assert_eq!(opens, 2);
    }

    #[test]
    fn tray_quit_discards_pending_and_incoming_navigation() {
        let mut pending = Some(tray::Destination::Proxies);
        update_pending_destination(&mut pending, None, false);
        assert_eq!(pending, Some(tray::Destination::Proxies));
        update_pending_destination(&mut pending, Some(tray::Destination::Settings), true);
        assert_eq!(pending, None);
    }

    #[test]
    fn native_close_veto_does_not_depend_on_a_stale_tray_poll() {
        assert_eq!(native_close(false, false), NativeClose::BeginCleanQuit);
        assert_eq!(native_close(true, false), NativeClose::HideToTray);
        assert_eq!(native_close(false, true), NativeClose::KeepWindow);
        assert_eq!(native_close(true, true), NativeClose::KeepWindow);
    }

    #[test]
    fn launch_language_uses_cli_then_saved_then_system() {
        let mut prefs = preferences::Preferences::default();
        assert_eq!(select_locale(&prefs, None, Some("zh-CN")), Locale::ZhCn);
        prefs.set_language(LanguagePreference::En).unwrap();
        assert_eq!(select_locale(&prefs, None, Some("zh-CN")), Locale::En);
        assert_eq!(
            select_locale(&prefs, Some("zh-CN"), Some("en")),
            Locale::ZhCn
        );
        assert_eq!(
            select_locale(&prefs, Some("unsupported"), Some("zh-CN")),
            Locale::En
        );
        assert_eq!(prefs.language(), LanguagePreference::En);
        prefs.set_language(LanguagePreference::ZhCn).unwrap();
        assert_eq!(select_locale(&prefs, None, Some("en")), Locale::ZhCn);
        assert_eq!(select_locale(&prefs, Some("en"), Some("zh-CN")), Locale::En);
        prefs.set_language(LanguagePreference::System).unwrap();
        assert_eq!(select_locale(&prefs, None, Some("en")), Locale::En);
        assert_eq!(select_locale(&prefs, None, None), Locale::En);
    }

    #[test]
    fn capture_and_no_preferences_disable_storage() {
        for (remember, capturing) in [(false, false), (false, true), (true, true)] {
            assert!(!preferences_enabled(remember, capturing));
            let (mut prefs, _) =
                preferences::Preferences::discover(preferences_enabled(remember, capturing));
            assert_eq!(prefs.language(), LanguagePreference::System);
            prefs.set_language(LanguagePreference::En).unwrap();
            assert_eq!(
                preferences::Preferences::discover(false).0.language(),
                LanguagePreference::System
            );
        }
        assert!(preferences_enabled(true, false));
    }

    #[test]
    fn only_looks_beside_the_paw_executable_for_the_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let paw = dir.path().join("meow-paw");
        assert!(engine_beside(&paw).is_none());
        let name = if cfg!(windows) { "meow.exe" } else { "meow" };
        let core = dir.path().join(name);
        std::fs::write(&core, "test file").unwrap();
        assert_eq!(engine_beside(&paw), Some(core));
    }
}
