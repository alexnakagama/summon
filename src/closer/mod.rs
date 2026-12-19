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
    #[error("unexpected reply from KWin: {0:?}")]
    BadReply(String),
}

/// The windows a KWin script acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target<'a> {
    /// Every window of the app with this desktop id.
    App(&'a str),
    /// The one window with this KWin id.
    Window(&'a str),
}

pub trait WindowCloser {
    /// Asks every targeted window to close and returns how many were asked.
    fn close_windows(&self, target: Target) -> Result<u32, CloseError>;
}

pub trait UnitKiller {
    /// Sends SIGTERM to the app's units and returns how many there were.
    fn terminate_units(&self, id: &str) -> Result<u32, CloseError>;
}
