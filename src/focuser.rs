//! Brings an app's window to the front with a one-shot KWin script (ADR 0003).

use crate::closer::CloseError;
use crate::closer::kwin::{js_string, report, run_script};

pub trait WindowFocuser {
    /// Activates the app's topmost window; `false` when the app has no window.
    fn focus_window(&self, id: &str) -> Result<bool, CloseError>;
}

#[derive(Debug, Default)]
pub struct KwinFocuser;

/// `stackingOrder` runs from bottom to top, so the last match is the topmost.
fn script(id: &str) -> String {
    format!(
        r#"const target = {target};
let found = null;
for (const window of workspace.stackingOrder) {{
    if (window.desktopFileName === target && window.normalWindow) {{
        found = window;
    }}
}}
if (found !== null) {{
    workspace.activeWindow = found;
}}
{report}
"#,
        target = js_string(id),
        report = report("found === null ? 0 : 1")
    )
}

impl WindowFocuser for KwinFocuser {
    fn focus_window(&self, id: &str) -> Result<bool, CloseError> {
        Ok(run_script("focus", &script(id))? > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_targets_the_escaped_id_and_activates() {
        let script = script("a\"b");
        assert!(script.contains(r#"const target = "a\u0022b";"#));
        assert!(script.contains("workspace.stackingOrder"));
        assert!(script.contains("workspace.activeWindow = found;"));
        assert!(script.contains(r#""Report", String(found === null ? 0 : 1));"#));
        assert!(!script.contains("closeWindow"));
    }

    #[test]
    #[ignore = "moves focus to a real KCalc window"]
    fn manual_focus_kcalc() {
        assert!(KwinFocuser.focus_window("org.kde.kcalc").unwrap());
    }
}
