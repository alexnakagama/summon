//! Asking the user which app was meant when a match is ambiguous.

use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use notify_rust::{Notification, NotificationResponse, Timeout};
use zbus::connection;

use crate::index::AppEntry;

const NOTIFICATIONS: &str = "org.freedesktop.Notifications";
const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";

/// How long the buttons stay up.
const EXPIRY: Duration = Duration::from_secs(10);
/// When to give up on a server that never says the notification closed.
const BACKSTOP: Duration = Duration::from_secs(12);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

pub trait Chooser {
    /// Returns the index into `options` of the picked app, or `None` when the
    /// user picked nothing.
    fn choose(&self, question: &str, options: &[&AppEntry]) -> Option<usize>;
}

/// Asks with a desktop notification that has one button per option.
pub struct NotificationChooser;

/// What the thread waiting on the notification reports.
enum Event {
    Shown(u32),
    Answered(Option<usize>),
}

impl Chooser for NotificationChooser {
    fn choose(&self, question: &str, options: &[&AppEntry]) -> Option<usize> {
        let mut notification = Notification::new();
        notification
            .appname("summon")
            .summary("summon")
            .body(question)
            .timeout(Timeout::from(EXPIRY));
        for (index, label) in labels(options).iter().enumerate() {
            notification.action(&index.to_string(), label);
        }

        let count = options.len();
        let (sender, receiver) = mpsc::channel();
        // Not joined: waiting for a response blocks, and may never return.
        thread::spawn(move || ask(&notification, count, &sender));

        let deadline = Instant::now() + BACKSTOP;
        let mut shown = None;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(left) {
                Ok(Event::Shown(id)) => shown = Some(id),
                Ok(Event::Answered(picked)) => return picked,
                Err(mpsc::RecvTimeoutError::Disconnected) => return None,
                Err(mpsc::RecvTimeoutError::Timeout) => break,
            }
        }
        if let Some(id) = shown
            && let Err(error) = close(id)
        {
            eprintln!("cannot close the notification: {error}");
        }
        None
    }
}

/// Shows the notification and reports its id, then the answer. A send fails only
/// after the backstop, when nobody is listening any more.
fn ask(notification: &Notification, count: usize, sender: &Sender<Event>) {
    let handle = match notification.show() {
        Ok(handle) => handle,
        Err(error) => {
            eprintln!("cannot show a notification: {error}");
            return;
        }
    };
    let _ = sender.send(Event::Shown(handle.id()));
    let waited = handle.wait_for_response(|response: &NotificationResponse| {
        let _ = sender.send(Event::Answered(selected(response, count)));
    });
    if let Err(error) = waited {
        eprintln!("cannot wait for the notification: {error}");
    }
}

fn close(id: u32) -> zbus::Result<()> {
    zbus::block_on(async {
        let bus = connection::Builder::session()
            .method_timeout(CLOSE_TIMEOUT)
            .build()
            .await?;
        bus.call_method(
            Some(NOTIFICATIONS),
            NOTIFICATIONS_PATH,
            Some(NOTIFICATIONS),
            "CloseNotification",
            &(id,),
        )
        .await?;
        Ok(())
    })
}

/// Button labels, in the order of `options`. The id is added only to names that
/// more than one option has.
fn labels(options: &[&AppEntry]) -> Vec<String> {
    options
        .iter()
        .map(|app| {
            let shared = options.iter().filter(|o| o.name == app.name).count() > 1;
            if shared {
                format!("{} ({})", app.name, app.id)
            } else {
                app.name.clone()
            }
        })
        .collect()
}

/// The picked index, given that action keys are the indexes of `count` options.
fn selected(response: &NotificationResponse, count: usize) -> Option<usize> {
    match response {
        NotificationResponse::Action(key) => key.parse().ok().filter(|&i| i < count),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use notify_rust::CloseReason;

    use super::*;

    fn app(id: &str, name: &str) -> AppEntry {
        AppEntry {
            id: id.to_string(),
            name: name.to_string(),
            generic_name: None,
            keywords: Vec::new(),
            path: PathBuf::new(),
        }
    }

    #[test]
    fn labels_are_names_in_order() {
        let (a, b) = (app("firefox", "Firefox"), app("firewall", "Firewall"));
        assert_eq!(labels(&[&a, &b]), ["Firefox", "Firewall"]);
    }

    #[test]
    fn labels_add_the_id_only_to_shared_names() {
        let a = app("org.mozilla.firefox", "Firefox");
        let b = app("firefox-nightly", "Firefox");
        let c = app("firewall", "Firewall");
        assert_eq!(
            labels(&[&a, &b, &c]),
            [
                "Firefox (org.mozilla.firefox)",
                "Firefox (firefox-nightly)",
                "Firewall"
            ]
        );
    }

    #[test]
    fn selected_is_the_clicked_button() {
        let response = NotificationResponse::Action("1".to_string());
        assert_eq!(selected(&response, 2), Some(1));
    }

    #[test]
    fn selected_is_none_without_a_button_click() {
        let closed = NotificationResponse::Closed(CloseReason::Dismissed);
        assert_eq!(selected(&NotificationResponse::Default, 2), None);
        assert_eq!(selected(&closed, 2), None);
    }

    #[test]
    fn selected_rejects_junk_and_out_of_range_keys() {
        for key in ["", "firefox", "-1", "2"] {
            let response = NotificationResponse::Action(key.to_string());
            assert_eq!(selected(&response, 2), None, "{key:?}");
        }
    }
}
