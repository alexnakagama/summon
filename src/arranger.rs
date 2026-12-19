//! Minimizes, maximizes, fullscreens or restores an app's windows with a one-shot
//! KWin script (ADR 0003).

use crate::closer::kwin::{report, run_script, target_js};
use crate::closer::{CloseError, Target};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Minimize,
    Maximize,
    Fullscreen,
    Restore,
    TileLeft,
    TileRight,
    /// Counted from 1.
    MoveToDesktop(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arranged {
    Done,
    /// There is no targeted window.
    NotRunning,
    /// The window does not allow the action.
    Unsupported,
    /// The desktop asked for does not exist.
    NoSuchDesktop,
}

pub trait WindowArranger {
    /// `Minimize` acts on all the targeted windows, the others on the topmost one.
    /// `MoveToDesktop` neither activates the window nor switches desktop.
    fn arrange(&self, target: Target, action: WindowAction) -> Result<Arranged, CloseError>;
}

#[derive(Debug, Default)]
pub struct KwinArranger;

/// Puts the topmost window on one half of its screen; `x` is a JS expression for
/// the left edge. A full screen window is never `moveable`, so it passes the check.
fn tile(x: &str) -> String {
    format!(
        r#"if (top !== undefined) {{
    if (top.fullScreen || (top.moveable && top.resizeable)) {{
        top.fullScreen = false;
        top.setMaximize(false, false);
        top.minimized = false;
        const area = workspace.clientArea(KWin.MaximizeArea, top);
        const width = Math.floor(area.width / 2);
        top.frameGeometry = {{ x: {x}, y: area.y, width: width, height: area.height }};
        workspace.activeWindow = top;
        result = 1;
    }} else {{
        result = -1;
    }}
}}"#
    )
}

/// The script reports 1 when done, 0 without a window, -1 when unsupported and -2
/// without such a desktop.
fn script(target: Target, action: WindowAction) -> String {
    let (value, property) = target_js(target);
    let body = match action {
        // Every window, or minimizing the topmost would only reveal the next one.
        WindowAction::Minimize => r#"for (const window of windows) {
    if (window.minimizable) {
        window.minimized = true;
        result = 1;
    } else if (result === 0) {
        result = -1;
    }
}"#
        .to_string(),
        WindowAction::Maximize => r#"if (top !== undefined) {
    if (top.maximizable) {
        workspace.activeWindow = top;
        top.setMaximize(true, true);
        result = 1;
    } else {
        result = -1;
    }
}"#
        .to_string(),
        WindowAction::Fullscreen => r#"if (top !== undefined) {
    if (top.fullScreenable) {
        workspace.activeWindow = top;
        top.fullScreen = true;
        result = 1;
    } else {
        result = -1;
    }
}"#
        .to_string(),
        WindowAction::Restore => r#"if (top !== undefined) {
    top.fullScreen = false;
    top.setMaximize(false, false);
    top.minimized = false;
    workspace.activeWindow = top;
    result = 1;
}"#
        .to_string(),
        WindowAction::TileLeft => tile("area.x"),
        // From the right edge, so an odd width leaves no gap there.
        WindowAction::TileRight => tile("area.x + area.width - width"),
        WindowAction::MoveToDesktop(number) => format!(
            r#"if (top !== undefined) {{
    const desktop = workspace.desktops[{number} - 1];
    if (desktop !== undefined) {{
        top.desktops = [desktop];
        result = 1;
    }} else {{
        result = -2;
    }}
}}"#
        ),
    };
    // `stackingOrder` runs from bottom to top, so the last match is the topmost.
    format!(
        r#"const target = {target};
const windows = workspace.stackingOrder.filter(
    (window) => {property} === target && window.normalWindow
);
const top = windows[windows.length - 1];
let result = 0;
{body}
{report}
"#,
        target = value,
        report = report("result")
    )
}

impl WindowArranger for KwinArranger {
    fn arrange(&self, target: Target, action: WindowAction) -> Result<Arranged, CloseError> {
        Ok(match run_script("arrange", &script(target, action))? {
            0 => Arranged::NotRunning,
            count if count > 0 => Arranged::Done,
            -2 => Arranged::NoSuchDesktop,
            _ => Arranged::Unsupported,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACTIONS: [WindowAction; 7] = [
        WindowAction::Minimize,
        WindowAction::Maximize,
        WindowAction::Fullscreen,
        WindowAction::Restore,
        WindowAction::TileLeft,
        WindowAction::TileRight,
        WindowAction::MoveToDesktop(1),
    ];

    #[test]
    fn every_script_targets_the_escaped_id_reports_and_never_closes() {
        for action in ACTIONS {
            let script = script(Target::App("a\"b"), action);
            assert!(script.contains(r#"const target = "a\u0022b";"#));
            assert!(script.contains("workspace.stackingOrder"));
            assert!(script.contains(r#""Report", String(result));"#));
            assert!(!script.contains("closeWindow"));
        }
    }

    #[test]
    fn a_window_target_is_compared_by_id() {
        let script = script(Target::Window("x"), WindowAction::Minimize);
        assert!(script.contains("String(window.internalId) === target && window.normalWindow"));
        assert!(!script.contains("desktopFileName"));
    }

    #[test]
    fn minimize_acts_on_every_window() {
        let script = script(Target::App("x"), WindowAction::Minimize);
        assert!(script.contains("for (const window of windows)"));
        assert!(script.contains("window.minimizable"));
        assert!(script.contains("window.minimized = true;"));
        assert!(!script.contains("workspace.activeWindow"));
    }

    #[test]
    fn maximize_and_fullscreen_check_and_activate_the_topmost() {
        let maximize = script(Target::App("x"), WindowAction::Maximize);
        assert!(maximize.contains("top.maximizable"));
        assert!(maximize.contains("top.setMaximize(true, true);"));
        assert!(maximize.contains("workspace.activeWindow = top;"));

        let fullscreen = script(Target::App("x"), WindowAction::Fullscreen);
        assert!(fullscreen.contains("top.fullScreenable"));
        assert!(fullscreen.contains("top.fullScreen = true;"));
        assert!(fullscreen.contains("workspace.activeWindow = top;"));
    }

    #[test]
    fn restore_undoes_all_three() {
        let script = script(Target::App("x"), WindowAction::Restore);
        assert!(script.contains("top.fullScreen = false;"));
        assert!(script.contains("top.setMaximize(false, false);"));
        assert!(script.contains("top.minimized = false;"));
        assert!(script.contains("workspace.activeWindow = top;"));
    }

    #[test]
    fn tiling_checks_clears_the_states_and_activates_the_topmost() {
        for (action, x) in [
            (WindowAction::TileLeft, "x: area.x,"),
            (WindowAction::TileRight, "x: area.x + area.width - width,"),
        ] {
            let script = script(Target::App("x"), action);
            assert!(script.contains("top.moveable && top.resizeable"));
            assert!(script.contains("top.fullScreen = false;"));
            assert!(script.contains("top.setMaximize(false, false);"));
            assert!(script.contains("top.minimized = false;"));
            assert!(script.contains("workspace.clientArea(KWin.MaximizeArea, top)"));
            assert!(script.contains("top.frameGeometry = {"));
            assert!(script.contains(x));
            assert!(script.contains("workspace.activeWindow = top;"));
        }
    }

    #[test]
    fn moving_to_a_desktop_counts_from_one_and_does_not_activate() {
        let script = script(Target::App("x"), WindowAction::MoveToDesktop(2));
        assert!(script.contains("workspace.desktops[2 - 1]"));
        assert!(script.contains("top.desktops = [desktop];"));
        assert!(script.contains("result = -2;"));
        assert!(!script.contains("workspace.activeWindow"));
    }

    #[test]
    #[ignore = "moves a real KCalc window"]
    fn manual_arrange_kcalc() {
        for action in [
            WindowAction::Minimize,
            WindowAction::Maximize,
            WindowAction::Fullscreen,
            WindowAction::Restore,
        ] {
            let arranged = KwinArranger
                .arrange(Target::App("org.kde.kcalc"), action)
                .unwrap();
            assert_eq!(arranged, Arranged::Done, "{action:?}");
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }

    #[test]
    #[ignore = "moves a real KCalc window"]
    fn manual_place_kcalc() {
        use WindowAction::{Fullscreen, Maximize, Restore, TileLeft, TileRight};
        // Each half from a normal, a maximized and a full screen window.
        for action in [
            Restore, TileLeft, TileRight, Maximize, TileLeft, Maximize, TileRight, Fullscreen,
            TileLeft, Fullscreen, TileRight, Restore,
        ] {
            println!("{action:?}");
            let arranged = KwinArranger
                .arrange(Target::App("org.kde.kcalc"), action)
                .unwrap();
            assert_eq!(arranged, Arranged::Done, "{action:?}");
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    }
}
