//! Changes the default output's volume through `wpctl` (ADR 0018).

use std::process::{Command, Stdio};
use std::time::Duration;

use crate::launcher::{LaunchError, run_with_timeout};

const TIMEOUT: Duration = Duration::from_secs(2);
const SINK: &str = "@DEFAULT_AUDIO_SINK@";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeAction {
    Up,
    Down,
    Mute,
    Unmute,
}

pub trait Volume {
    fn change(&self, action: VolumeAction) -> Result<(), LaunchError>;
}

#[derive(Debug)]
pub struct WpctlVolume {
    program: String,
}

impl Default for WpctlVolume {
    fn default() -> Self {
        Self {
            program: "wpctl".to_owned(),
        }
    }
}

impl WpctlVolume {
    fn command(&self, action: VolumeAction) -> Command {
        let args: [&str; 3] = match action {
            // `-l 1.0` caps the volume at 100%.
            VolumeAction::Up => ["set-volume", "-l", "1.0"],
            VolumeAction::Down => ["set-volume", "-l", "1.0"],
            VolumeAction::Mute => ["set-mute", SINK, "1"],
            VolumeAction::Unmute => ["set-mute", SINK, "0"],
        };
        let mut command = Command::new(&self.program);
        command.args(args);
        match action {
            VolumeAction::Up => command.args([SINK, "5%+"]),
            VolumeAction::Down => command.args([SINK, "5%-"]),
            VolumeAction::Mute | VolumeAction::Unmute => &mut command,
        };
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }
}

impl Volume for WpctlVolume {
    fn change(&self, action: VolumeAction) -> Result<(), LaunchError> {
        run_with_timeout(self.command(action), TIMEOUT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(action: VolumeAction) -> Vec<String> {
        WpctlVolume::default()
            .command(action)
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn raises_and_lowers_by_five_percent_capped_at_full() {
        assert_eq!(
            args(VolumeAction::Up),
            ["set-volume", "-l", "1.0", SINK, "5%+"]
        );
        assert_eq!(
            args(VolumeAction::Down),
            ["set-volume", "-l", "1.0", SINK, "5%-"]
        );
    }

    #[test]
    fn mutes_and_unmutes_the_default_sink() {
        assert_eq!(args(VolumeAction::Mute), ["set-mute", SINK, "1"]);
        assert_eq!(args(VolumeAction::Unmute), ["set-mute", SINK, "0"]);
    }

    #[test]
    fn reports_a_missing_program() {
        let volume = WpctlVolume {
            program: "summon-no-such-program".to_owned(),
        };
        let error = volume.change(VolumeAction::Up).unwrap_err();
        assert!(matches!(error, LaunchError::MissingProgram(_)));
    }

    #[test]
    fn reports_a_failed_exit() {
        let volume = WpctlVolume {
            program: "false".to_owned(),
        };
        let error = volume.change(VolumeAction::Mute).unwrap_err();
        assert!(matches!(error, LaunchError::Failed { .. }));
    }
}
