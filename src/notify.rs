//! A notification from the system, for news while Iruka's window is out of sight.
use futures::channel::oneshot;
use gpui_kit::Window;

/// Shows a notification. The receiver answers when it is clicked, and is cancelled when
/// it goes away without a click or could not be shown.
pub fn show(title: String, body: String, button: &'static str, window: &Window) -> oneshot::Receiver<()> {
    let (clicked, answer) = oneshot::channel();
    #[cfg(target_os = "linux")]
    {
        let _ = window;
        std::thread::spawn(move || {
            if let Ok(true) = futures::executor::block_on(ask(&title, &body, button)) {
                let _ = clicked.send(());
            }
        });
    }
    #[cfg(windows)]
    {
        let _ = button;
        crate::tray::notify(window, &title, &body, clicked);
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = (title, body, button, window, clicked);
    answer
}

/// Hands the notification to the desktop and waits for what becomes of it: whether it
/// was clicked. Specification: specifications.freedesktop.org/notification-spec.
#[cfg(target_os = "linux")]
async fn ask(title: &str, body: &str, button: &str) -> zbus::Result<bool> {
    use futures::StreamExt;
    use std::collections::HashMap;
    use zbus::zvariant::Value;
    const NAME: &str = "org.freedesktop.Notifications";
    const PATH: &str = "/org/freedesktop/Notifications";
    let bus = zbus::Connection::session().await?;
    // listening starts first, so a quick click is not missed
    let rule = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).interface(NAME)?.path(PATH)?.build();
    let mut signals = zbus::MessageStream::for_match_rule(rule, &bus, None).await?;
    let actions = ["default", button];
    let hints = HashMap::from([("desktop-entry", Value::from("iruka"))]);
    let sent = bus.call_method(Some(NAME), PATH, Some(NAME), "Notify", &("Iruka", 0u32, "iruka", title, body, &actions[..], hints, -1i32)).await?;
    let id: u32 = sent.body().deserialize()?;
    while let Some(message) = signals.next().await {
        let message = message?;
        let header = message.header();
        let about = |about: u32| about == id;
        match header.member().map(|m| m.as_str()) {
            Some("ActionInvoked") if message.body().deserialize::<(u32, String)>().is_ok_and(|(n, _)| about(n)) => return Ok(true),
            Some("NotificationClosed") if message.body().deserialize::<(u32, u32)>().is_ok_and(|(n, _)| about(n)) => return Ok(false),
            _ => {}
        }
    }
    Ok(false)
}
