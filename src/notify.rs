//! Desktop notifications.

pub trait Notifier {
    fn notify(&self, message: &str);
}

#[derive(Debug, Default)]
pub struct DesktopNotifier;

impl Notifier for DesktopNotifier {
    fn notify(&self, message: &str) {
        let shown = notify_rust::Notification::new()
            .appname("summon")
            .summary("summon")
            .body(message)
            .show();
        // The message is on stderr too, so a missing notification server is not fatal.
        if let Err(error) = shown {
            eprintln!("cannot show a notification: {error}");
        }
    }
}
