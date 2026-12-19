//! Finds the focused window with a one-shot KWin script (ADR 0003).

use crate::closer::CloseError;
use crate::closer::kwin::{report, run_script_text};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveWindow {
    /// KWin's id of the window.
    pub window: String,
    /// The desktop id of its app, which may be empty.
    pub app_id: String,
}

/// The focused window, or `None` when nothing or no normal window has focus.
pub fn capture() -> Result<Option<ActiveWindow>, CloseError> {
    parse(&run_script_text("active", &script())?)
}

fn script() -> String {
    format!(
        r#"const active = workspace.activeWindow;
{report}
"#,
        report = report(
            r#"active && active.normalWindow ? String(active.internalId) + "\t" + active.desktopFileName : """#
        )
    )
}

/// A reply is `id<TAB>desktopFileName`, or empty without a window.
fn parse(reply: &str) -> Result<Option<ActiveWindow>, CloseError> {
    if reply.is_empty() {
        return Ok(None);
    }
    match reply.split_once('\t') {
        Some((window, app_id)) if !window.is_empty() => Ok(Some(ActiveWindow {
            window: window.to_owned(),
            app_id: app_id.to_owned(),
        })),
        _ => Err(CloseError::BadReply(reply.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arranger::{Arranged, KwinArranger, WindowAction, WindowArranger};
    use crate::closer::Target;

    #[test]
    fn script_reports_only_a_normal_window() {
        let script = script();
        assert!(script.contains("workspace.activeWindow"));
        assert!(script.contains("active && active.normalWindow ?"));
        assert!(script.contains("String(active.internalId)"));
    }

    #[test]
    fn replies_are_parsed() {
        assert_eq!(parse("").unwrap(), None);
        let window = parse("{1}\torg.kde.kcalc").unwrap().unwrap();
        assert_eq!(window.window, "{1}");
        assert_eq!(window.app_id, "org.kde.kcalc");
        assert_eq!(parse("{1}\t").unwrap().unwrap().app_id, "");
        for bad in ["{1}", "\torg.kde.kcalc"] {
            assert!(matches!(parse(bad), Err(CloseError::BadReply(_))), "{bad}");
        }
    }

    #[test]
    #[ignore = "blinks the focused window"]
    fn manual_capture_the_active_window() {
        let active = capture().unwrap().expect("a focused window");
        for action in [WindowAction::Minimize, WindowAction::Restore] {
            let arranged = KwinArranger
                .arrange(Target::Window(&active.window), action)
                .unwrap();
            assert_eq!(arranged, Arranged::Done, "{action:?} {active:?}");
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
}
