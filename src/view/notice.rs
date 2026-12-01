use super::Paw;
use gpui_kit::component::{
    WindowExt,
    notification::{Notification, NotificationType},
};
use gpui_kit::{App, ClipboardItem, Window};
use meow_paw::i18n::{Locale, Message};

pub(super) fn push(
    action: &'static str,
    kind: NotificationType,
    message: &'static str,
    autohide: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let notice = Notification::from((kind, message))
        .id1::<Paw>(action)
        .autohide(autohide);
    window.push_notification(notice, cx);
}

pub(super) fn copy(
    value: String,
    locale: Locale,
    confirmation: Message,
    window: &mut Window,
    cx: &mut App,
) {
    cx.write_to_clipboard(ClipboardItem::new_string(value));
    report("clipboard", locale, Ok(confirmation), window, cx);
}

pub(super) fn report(
    action: &'static str,
    locale: Locale,
    result: Result<Message, Message>,
    window: &mut Window,
    cx: &mut App,
) -> Message {
    let (kind, message) = match result {
        Ok(message) => (NotificationType::Success, message),
        Err(message) => (NotificationType::Error, message),
    };
    push(action, kind, locale.message(message), true, window, cx);
    message
}
