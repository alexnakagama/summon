//! Fallback close: SIGTERM to the app's systemd units (ADR 0003 and 0004).

use std::time::Duration;

use zbus::{Connection, OwnedObjectPath, connection};

use super::{CloseError, UnitKiller};

const TIMEOUT: Duration = Duration::from_secs(2);
const SYSTEMD: &str = "org.freedesktop.systemd1";
const SYSTEMD_PATH: &str = "/org/freedesktop/systemd1";
const MANAGER: &str = "org.freedesktop.systemd1.Manager";
const SIGTERM: i32 = 15;

/// One row of `ListUnitsByPatterns`: name, description, load state, active state,
/// sub state, followed unit, unit path, job id, job type, job path.
type Unit = (
    String,
    String,
    String,
    String,
    String,
    String,
    OwnedObjectPath,
    u32,
    String,
    OwnedObjectPath,
);

#[derive(Debug, Default)]
pub struct SystemdKiller;

/// Escapes a desktop id the way it appears inside a unit name, e.g. `-` as `\x2d`.
fn escape(id: &str) -> String {
    let mut escaped = String::new();
    for (index, byte) in id.bytes().enumerate() {
        if byte.is_ascii_alphanumeric() || b":_".contains(&byte) || (byte == b'.' && index > 0) {
            escaped.push(char::from(byte));
        } else {
            escaped.push_str(&format!("\\x{byte:02x}"));
        }
    }
    escaped
}

fn unit_prefix(id: &str) -> String {
    format!("app-{}@", escape(id))
}

fn is_running_unit_of(id: &str, name: &str, active_state: &str) -> bool {
    name.starts_with(&unit_prefix(id))
        && name.ends_with(".service")
        && !matches!(active_state, "inactive" | "failed")
}

async fn terminate(bus: &Connection, id: &str) -> Result<u32, CloseError> {
    let pattern = format!("{}*.service", unit_prefix(id));
    let units: Vec<Unit> = bus
        .call_method(
            Some(SYSTEMD),
            SYSTEMD_PATH,
            Some(MANAGER),
            "ListUnitsByPatterns",
            &(Vec::<&str>::new(), vec![pattern.as_str()]),
        )
        .await?
        .body()
        .deserialize()?;

    let mut count = 0;
    for unit in units {
        let (name, active_state) = (&unit.0, &unit.3);
        if !is_running_unit_of(id, name, active_state) {
            continue;
        }
        // `KillUnit` rather than `StopUnit`, which escalates to SIGKILL.
        bus.call_method(
            Some(SYSTEMD),
            SYSTEMD_PATH,
            Some(MANAGER),
            "KillUnit",
            &(name.as_str(), "all", SIGTERM),
        )
        .await?;
        count += 1;
    }
    Ok(count)
}

impl UnitKiller for SystemdKiller {
    fn terminate_units(&self, id: &str) -> Result<u32, CloseError> {
        zbus::block_on(async {
            let bus = connection::Builder::session()
                .method_timeout(TIMEOUT)
                .build()
                .await?;
            terminate(&bus, id).await
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_names_escape_the_id() {
        assert_eq!(unit_prefix("org.kde.kcalc"), "app-org.kde.kcalc@");
        assert_eq!(unit_prefix("google-chrome"), r"app-google\x2dchrome@");
    }

    #[test]
    fn only_running_services_of_that_app_match() {
        let id = "org.kde.kcalc";
        assert!(is_running_unit_of(
            id,
            "app-org.kde.kcalc@1.service",
            "active"
        ));
        assert!(!is_running_unit_of(
            id,
            "app-org.kde.kcalc@1.service",
            "failed"
        ));
        assert!(!is_running_unit_of(
            id,
            "app-org.kde.kcalc2@1.service",
            "active"
        ));
        assert!(!is_running_unit_of(
            id,
            "app-org.kde.kcalc@1.scope",
            "active"
        ));
    }

    #[test]
    #[ignore = "sends SIGTERM to real KCalc units"]
    fn manual_terminate_kcalc() {
        let count = SystemdKiller.terminate_units("org.kde.kcalc").unwrap();
        println!("terminated {count}");
    }
}
