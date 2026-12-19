//! Runs one-shot KWin scripts that report back over D-Bus, and closes windows with one.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use zbus::{Connection, connection};

use super::{CloseError, Target, WindowCloser};

const TIMEOUT: Duration = Duration::from_secs(2);
const CALLBACK_NAME: &str = "org.summon.Callback";
const CALLBACK_PATH: &str = "/org/summon/Callback";
const KWIN: &str = "org.kde.KWin";
const SCRIPTING: &str = "org.kde.kwin.Scripting";

struct Callback(Sender<String>);

#[zbus::interface(name = "org.summon.Callback")]
impl Callback {
    fn report(&self, value: String) {
        // The receiver is gone only when the caller already gave up.
        let _ = self.0.send(value);
    }
}

#[derive(Debug, Default)]
pub struct KwinCloser;

/// Escapes everything that could end or change a JavaScript string literal.
pub(crate) fn js_string(text: &str) -> String {
    let mut literal = String::from("\"");
    for unit in text.encode_utf16() {
        match char::from_u32(unit.into()) {
            Some(c) if c.is_ascii_alphanumeric() || "._-@ ".contains(c) => literal.push(c),
            _ => literal.push_str(&format!("\\u{unit:04x}")),
        }
    }
    literal.push('"');
    literal
}

/// The script line that sends the value of a JavaScript expression back to `run_script_text`.
pub(crate) fn report(value: &str) -> String {
    format!(
        r#"callDBus("{CALLBACK_NAME}", "{CALLBACK_PATH}", "{CALLBACK_NAME}", "Report", String({value}));"#
    )
}

/// The value of a script's `target` and the expression on `window` to compare it with.
pub(crate) fn target_js(target: Target) -> (String, &'static str) {
    match target {
        Target::App(id) => (js_string(id), "window.desktopFileName"),
        Target::Window(id) => (js_string(id), "String(window.internalId)"),
    }
}

fn script(target: Target) -> String {
    let (value, property) = target_js(target);
    format!(
        r#"const target = {target};
let count = 0;
for (const window of workspace.windowList()) {{
    if ({property} === target && window.closeable) {{
        window.closeWindow();
        count++;
    }}
}}
{report}
"#,
        target = value,
        report = report("count")
    )
}

async fn load_and_run(bus: &Connection, path: &str, plugin: &str) -> Result<(), CloseError> {
    let number: i32 = bus
        .call_method(
            Some(KWIN),
            "/Scripting",
            Some(SCRIPTING),
            "loadScript",
            &(path, plugin),
        )
        .await
        .map_err(|error| CloseError::Unavailable(error.to_string()))?
        .body()
        .deserialize()?;
    if number < 0 {
        return Err(CloseError::Unavailable("script not loaded".to_owned()));
    }
    bus.call_method(
        Some(KWIN),
        format!("/Scripting/Script{number}").as_str(),
        Some("org.kde.kwin.Script"),
        "run",
        &(),
    )
    .await?;
    Ok(())
}

fn number(reply: &str) -> Result<i32, CloseError> {
    reply
        .parse()
        .map_err(|_| CloseError::BadReply(reply.to_owned()))
}

/// `run_script_text` for scripts that report a number.
pub(crate) fn run_script(action: &str, source: &str) -> Result<i32, CloseError> {
    number(&run_script_text(action, source)?)
}

/// Loads and runs `source` in KWin and returns what it reports. The script
/// is unloaded and its file removed even when it fails.
pub(crate) fn run_script_text(action: &str, source: &str) -> Result<String, CloseError> {
    let plugin = format!("summon-{action}-{}", std::process::id());
    let dir = env::var_os("XDG_RUNTIME_DIR").map_or_else(env::temp_dir, PathBuf::from);
    let file = dir.join(format!("{plugin}.js"));
    fs::write(&file, source)?;

    let (sender, receiver) = mpsc::channel();
    let result = zbus::block_on(async {
        let bus = connection::Builder::session()
            .method_timeout(TIMEOUT)
            .serve_at(CALLBACK_PATH, Callback(sender))
            .name(CALLBACK_NAME)
            .build()
            .await?;
        let ran = load_and_run(&bus, &file.to_string_lossy(), &plugin).await;
        Ok::<_, CloseError>((bus, ran))
    });

    let result = result.and_then(|(bus, ran)| {
        // Unload even after a failure, so no script stays behind in KWin.
        let reply = ran.and_then(|()| {
            receiver
                .recv_timeout(TIMEOUT)
                .map_err(|_| CloseError::NoReply(TIMEOUT))
        });
        // A failed unload must not turn a successful run into an error.
        let _ = zbus::block_on(bus.call_method(
            Some(KWIN),
            "/Scripting",
            Some(SCRIPTING),
            "unloadScript",
            &(plugin.as_str(),),
        ));
        reply
    });

    // A leftover file in the runtime directory is harmless and cleared at logout.
    let _ = fs::remove_file(&file);
    result
}

impl WindowCloser for KwinCloser {
    fn close_windows(&self, target: Target) -> Result<u32, CloseError> {
        Ok(run_script("close", &script(target))?.unsigned_abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_targets_the_id_and_reports() {
        let script = script(Target::App("org.kde.kcalc"));
        assert!(script.contains(r#"const target = "org.kde.kcalc";"#));
        assert!(script.contains("window.closeWindow()"));
        assert!(script.contains(r#""org.summon.Callback", "Report", String(count)"#));
    }

    #[test]
    fn script_compares_apps_by_name_and_windows_by_id() {
        let app = script(Target::App("x"));
        assert!(app.contains("window.desktopFileName === target"));
        let window = script(Target::Window("{1}"));
        assert!(window.contains(r#"const target = "\u007b1\u007d";"#));
        assert!(window.contains("String(window.internalId) === target"));
        assert!(!window.contains("desktopFileName"));
    }

    #[test]
    fn script_replies_parse_as_numbers() {
        assert_eq!(number("-1").unwrap(), -1);
        assert!(matches!(number("x"), Err(CloseError::BadReply(reply)) if reply == "x"));
    }

    #[test]
    fn hostile_ids_cannot_leave_the_string() {
        assert_eq!(js_string("a\"; x(\\"), r#""a\u0022\u003b x\u0028\u005c""#);
        assert_eq!(js_string("\n\u{2028}"), r#""\u000a\u2028""#);
    }

    #[test]
    #[ignore = "closes real KCalc windows"]
    fn manual_close_kcalc() {
        assert_eq!(
            KwinCloser
                .close_windows(Target::App("org.kde.kcalc"))
                .unwrap(),
            1
        );
    }
}
