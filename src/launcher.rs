//! Starts apps through `kstart` (ADR 0004).

use std::io;
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;

use wait_timeout::ChildExt;

/// `kstart` hangs on ids it does not know, so it always gets a time limit.
const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("`{0}` is not installed")]
    MissingProgram(String),
    #[error("cannot run `{program}`: {source}")]
    Io { program: String, source: io::Error },
    #[error("`{program}` did not finish within {limit:?}")]
    Timeout { program: String, limit: Duration },
    #[error("`{program}` failed: {status}")]
    Failed { program: String, status: ExitStatus },
}

pub trait Launcher {
    /// `id` must come from summon's own `.desktop` index.
    fn launch(&self, id: &str) -> Result<(), LaunchError>;
}

#[derive(Debug)]
pub struct KstartLauncher {
    program: String,
    timeout: Duration,
}

impl Default for KstartLauncher {
    fn default() -> Self {
        Self {
            program: "kstart".to_owned(),
            timeout: TIMEOUT,
        }
    }
}

impl KstartLauncher {
    fn command(&self, id: &str) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(["--application", id])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    fn run(&self, mut command: Command) -> Result<(), LaunchError> {
        let program = || self.program.clone();
        let io_error = |source| LaunchError::Io {
            program: program(),
            source,
        };
        let mut child = command.spawn().map_err(|source| match source.kind() {
            io::ErrorKind::NotFound => LaunchError::MissingProgram(program()),
            _ => io_error(source),
        })?;
        match child.wait_timeout(self.timeout).map_err(io_error)? {
            Some(status) if status.success() => Ok(()),
            Some(status) => Err(LaunchError::Failed {
                program: program(),
                status,
            }),
            None => {
                // Stops the hung helper only; no app runs inside it.
                child.kill().map_err(io_error)?;
                child.wait().map_err(io_error)?;
                Err(LaunchError::Timeout {
                    program: program(),
                    limit: self.timeout,
                })
            }
        }
    }
}

impl Launcher for KstartLauncher {
    fn launch(&self, id: &str) -> Result<(), LaunchError> {
        self.run(self.command(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launcher(program: &str) -> KstartLauncher {
        KstartLauncher {
            program: program.to_owned(),
            timeout: Duration::from_millis(200),
        }
    }

    #[test]
    fn passes_the_id_to_kstart() {
        let command = KstartLauncher::default().command("org.kde.kcalc");
        assert_eq!(command.get_program(), "kstart");
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args, ["--application", "org.kde.kcalc"]);
    }

    #[test]
    fn reports_a_missing_program() {
        let error = launcher("summon-no-such-program").launch("x").unwrap_err();
        assert!(matches!(error, LaunchError::MissingProgram(_)));
    }

    #[test]
    fn reports_a_failed_exit() {
        let error = launcher("false").launch("x").unwrap_err();
        assert!(matches!(error, LaunchError::Failed { .. }));
    }

    #[test]
    fn gives_up_on_a_hung_program() {
        let launcher = launcher("sleep");
        let mut command = Command::new("sleep");
        command.arg("30");
        let error = launcher.run(command).unwrap_err();
        assert!(matches!(error, LaunchError::Timeout { .. }));
    }

    #[test]
    #[ignore = "opens KCalc on the real desktop"]
    fn manual_launch_kcalc() {
        KstartLauncher::default().launch("org.kde.kcalc").unwrap();
    }
}
