//! Waits for an app to show a new window, using a one-shot KWin script (ADR 0017).

use std::time::{Duration, Instant};

use crate::closer::CloseError;
use crate::closer::kwin::{js_string, report, run_script_text};

const INTERVAL: Duration = Duration::from_millis(250);
/// How long to wait for a new window when the app already had windows.
const LIMIT_RUNNING: Duration = Duration::from_secs(3);
/// How long to wait for the first window of an app that wasn't running.
const LIMIT_STARTING: Duration = Duration::from_secs(10);

pub trait WindowWatcher {
    /// The ids of the app's normal windows.
    fn windows(&self, id: &str) -> Result<Vec<String>, CloseError>;

    /// Waits for a window of the app that is not in `before`; `None` on timeout.
    fn wait_for_new(&self, id: &str, before: &[String]) -> Result<Option<String>, CloseError>;
}

#[derive(Debug, Default)]
pub struct KwinWatcher;

fn script(id: &str) -> String {
    format!(
        r#"const target = {target};
const ids = [];
for (const window of workspace.windowList()) {{
    if (window.desktopFileName === target && window.normalWindow) {{
        ids.push(String(window.internalId));
    }}
}}
{report}
"#,
        target = js_string(id),
        report = report(r#"ids.join("\n")"#)
    )
}

/// A reply is the window ids, one per line; empty without windows.
fn parse(reply: &str) -> Vec<String> {
    reply
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Lists until a window not in `before` shows up or `limit` has passed.
fn poll(
    mut list: impl FnMut() -> Result<Vec<String>, CloseError>,
    before: &[String],
    interval: Duration,
    limit: Duration,
) -> Result<Option<String>, CloseError> {
    let start = Instant::now();
    loop {
        if let Some(new) = list()?.into_iter().find(|id| !before.contains(id)) {
            return Ok(Some(new));
        }
        if start.elapsed() >= limit {
            return Ok(None);
        }
        std::thread::sleep(interval);
    }
}

impl WindowWatcher for KwinWatcher {
    fn windows(&self, id: &str) -> Result<Vec<String>, CloseError> {
        Ok(parse(&run_script_text("watch", &script(id))?))
    }

    fn wait_for_new(&self, id: &str, before: &[String]) -> Result<Option<String>, CloseError> {
        let limit = if before.is_empty() {
            LIMIT_STARTING
        } else {
            LIMIT_RUNNING
        };
        poll(|| self.windows(id), before, INTERVAL, limit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn script_lists_normal_windows_of_the_escaped_id() {
        let script = script("a\"b");
        assert!(script.contains(r#"const target = "a\u0022b";"#));
        assert!(script.contains("window.normalWindow"));
        assert!(script.contains("String(window.internalId)"));
        assert!(script.contains("ids.join"));
    }

    #[test]
    fn replies_are_parsed() {
        assert!(parse("").is_empty());
        assert_eq!(parse("{1}\n{2}"), ids(&["{1}", "{2}"]));
    }

    #[test]
    fn poll_returns_the_first_new_window() {
        let mut replies = vec![ids(&["{1}"]), ids(&["{1}", "{2}"])].into_iter();
        let found = poll(
            || Ok(replies.next().unwrap()),
            &ids(&["{1}"]),
            Duration::ZERO,
            Duration::from_secs(5),
        );
        assert_eq!(found.unwrap(), Some("{2}".to_owned()));
    }

    #[test]
    fn poll_gives_up_after_the_limit() {
        let found = poll(
            || Ok(ids(&["{1}"])),
            &ids(&["{1}"]),
            Duration::ZERO,
            Duration::ZERO,
        );
        assert_eq!(found.unwrap(), None);
    }

    #[test]
    fn poll_passes_on_a_failed_listing() {
        let found = poll(
            || Err(CloseError::BadReply("x".to_owned())),
            &[],
            Duration::ZERO,
            Duration::ZERO,
        );
        assert!(found.is_err());
    }
}
