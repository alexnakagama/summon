//! Closes apps: windows first through KWin, systemd units as the fallback (ADR 0003).

pub mod kwin;
pub mod units;

use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum CloseError {
    #[error("D-Bus: {0}")]
    Bus(#[from] zbus::Error),
    #[error("cannot write the KWin script: {0}")]
    Script(#[from] std::io::Error),
    #[error("KWin is unavailable: {0}")]
    Unavailable(String),
    #[error("KWin did not answer within {0:?}")]
    NoReply(Duration),
}

pub trait WindowCloser {
    /// Asks every window of the app to close and returns how many were asked.
    fn close_windows(&self, id: &str) -> Result<u32, CloseError>;
}

pub trait UnitKiller {
    /// Sends SIGTERM to the app's units and returns how many there were.
    fn terminate_units(&self, id: &str) -> Result<u32, CloseError>;
}
