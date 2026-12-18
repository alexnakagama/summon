//! Closes windows with a one-shot KWin script that reports back over D-Bus.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use zbus::{Connection, connection};

use super::{CloseError, WindowCloser};

const TIMEOUT: Duration = Duration::from_secs(2);
const CALLBACK_NAME: &str = "org.summon.Callback";
const CALLBACK_PATH: &str = "/org/summon/Callback";
const KWIN: &str = "org.kde.KWin";
const SCRIPTING: &str = "org.kde.kwin.Scripting";

struct Callback(Sender<i32>);

#[zbus::interface(name = "org.summon.Callback")]
impl Callback {
    fn report(&self, count: i32) {
        // The receiver is gone only when the caller already gave up.
        let _ = self.0.send(count);
    }
}

#[derive(Debug, Default)]
pub struct KwinCloser;

/// Escapes everything that could end or change a JavaScript string literal.
fn js_string(text: &str) -> String {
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

fn script(id: &str) -> String {
    format!(
        r#"const target = {target};
let count = 0;
for (const window of workspace.windowList()) {{
    if (window.desktopFileName === target && window.closeable) {{
        window.closeWindow();
        count++;
    }}
}}
callDBus("{CALLBACK_NAME}", "{CALLBACK_PATH}", "{CALLBACK_NAME}", "Report", count);
"#,
        target = js_string(id)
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

impl WindowCloser for KwinCloser {
    fn close_windows(&self, id: &str) -> Result<u32, CloseError> {
        let plugin = format!("summon-close-{}", std::process::id());
        let dir = env::var_os("XDG_RUNTIME_DIR").map_or_else(env::temp_dir, PathBuf::from);
        let file = dir.join(format!("{plugin}.js"));
        fs::write(&file, script(id))?;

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
            // A failed unload must not turn a successful close into an error.
            let _ = zbus::block_on(bus.call_method(
                Some(KWIN),
                "/Scripting",
                Some(SCRIPTING),
                "unloadScript",
                &(plugin.as_str(),),
            ));
            Ok(reply?.unsigned_abs())
        });

        // A leftover file in the runtime directory is harmless and cleared at logout.
        let _ = fs::remove_file(&file);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_targets_the_id_and_reports() {
        let script = script("org.kde.kcalc");
        assert!(script.contains(r#"const target = "org.kde.kcalc";"#));
        assert!(script.contains("window.closeWindow()"));
        assert!(script.contains(r#""org.summon.Callback", "Report", count"#));
    }

    #[test]
    fn hostile_ids_cannot_leave_the_string() {
        assert_eq!(js_string("a\"; x(\\"), r#""a\u0022\u003b x\u0028\u005c""#);
        assert_eq!(js_string("\n\u{2028}"), r#""\u000a\u2028""#);
    }

    #[test]
    #[ignore = "closes real KCalc windows"]
    fn manual_close_kcalc() {
        assert_eq!(KwinCloser.close_windows("org.kde.kcalc").unwrap(), 1);
    }
}
