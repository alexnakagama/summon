//! Controls media players over MPRIS (ADR 0018).

use std::time::Duration;

use zbus::{Connection, connection};

use crate::index::AppEntry;

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("D-Bus: {0}")]
    Bus(#[from] zbus::Error),
    #[error("cannot read a player property: {0}")]
    Property(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaAction {
    Play,
    Pause,
    Next,
    Previous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Playing,
    Paused,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    pub bus_name: String,
    pub identity: String,
    pub desktop_entry: Option<String>,
    pub status: Status,
}

pub trait MediaPlayer {
    /// Every MPRIS player on the session bus.
    fn players(&self) -> Result<Vec<Player>, MediaError>;
    /// Sends `action` to one player.
    fn send(&self, bus_name: &str, action: MediaAction) -> Result<(), MediaError>;
}

/// Whether `player` belongs to `app`: same desktop entry (or its last dot segment), or same name.
fn belongs_to(player: &Player, app: &AppEntry) -> bool {
    let id = app.id.strip_suffix(".desktop").unwrap_or(&app.id);
    let last = id.rsplit('.').next().unwrap_or(id);
    let entry_matches = player.desktop_entry.as_deref().is_some_and(|entry| {
        let entry = entry.strip_suffix(".desktop").unwrap_or(entry);
        entry.eq_ignore_ascii_case(id) || entry.eq_ignore_ascii_case(last)
    });
    entry_matches || player.identity.eq_ignore_ascii_case(&app.name)
}

/// The players an action should go to. `Pause` goes to every Playing candidate;
/// anything else goes to one: Playing first, then Paused, then Stopped, ties by bus name.
pub fn pick<'a>(
    players: &'a [Player],
    app: Option<&AppEntry>,
    action: MediaAction,
) -> Vec<&'a Player> {
    let mut candidates: Vec<&Player> = players
        .iter()
        .filter(|player| app.is_none_or(|app| belongs_to(player, app)))
        .collect();
    candidates.sort_by(|a, b| a.bus_name.cmp(&b.bus_name));
    if action == MediaAction::Pause {
        candidates.retain(|player| player.status == Status::Playing);
        return candidates;
    }
    [Status::Playing, Status::Paused, Status::Stopped]
        .into_iter()
        .find_map(|status| candidates.iter().find(|player| player.status == status))
        .map(|player| vec![*player])
        .unwrap_or_default()
}

const TIMEOUT: Duration = Duration::from_secs(2);
const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const ROOT: &str = "org.mpris.MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

#[derive(Debug, Default)]
pub struct MprisPlayer;

async fn property<T>(bus: &Connection, name: &str, interface: &str, key: &str) -> zbus::Result<T>
where
    T: TryFrom<zbus::OwnedVariant>,
    T::Error: Into<zbus::Error>,
{
    let reply = bus
        .call_method(Some(name), PATH, Some(PROPERTIES), "Get", &(interface, key))
        .await?;
    let value: zbus::OwnedVariant = reply.body().deserialize()?;
    T::try_from(value).map_err(Into::into)
}

async fn read_player(bus: &Connection, name: &str) -> Result<Player, MediaError> {
    let identity: String = property(bus, name, ROOT, "Identity").await?;
    // `DesktopEntry` is optional in MPRIS.
    let desktop_entry: Option<String> = property(bus, name, ROOT, "DesktopEntry").await.ok();
    let status: String = property(bus, name, PLAYER, "PlaybackStatus").await?;
    let status = match status.as_str() {
        "Playing" => Status::Playing,
        "Paused" => Status::Paused,
        "Stopped" => Status::Stopped,
        other => return Err(MediaError::Property(format!("PlaybackStatus {other:?}"))),
    };
    Ok(Player {
        bus_name: name.to_owned(),
        identity,
        desktop_entry,
        status,
    })
}

async fn list(bus: &Connection) -> Result<Vec<Player>, MediaError> {
    let reply = bus
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "ListNames",
            &(),
        )
        .await?;
    let names: Vec<String> = reply.body().deserialize()?;
    let mut players = Vec::new();
    for name in names.iter().filter(|name| name.starts_with(PREFIX)) {
        // A player that vanished or misbehaves must not hide the others.
        if let Ok(player) = read_player(bus, name).await {
            players.push(player);
        }
    }
    Ok(players)
}

impl MediaPlayer for MprisPlayer {
    fn players(&self) -> Result<Vec<Player>, MediaError> {
        zbus::block_on(async {
            let bus = connection::Builder::session()
                .method_timeout(TIMEOUT)
                .build()
                .await?;
            list(&bus).await
        })
    }

    fn send(&self, bus_name: &str, action: MediaAction) -> Result<(), MediaError> {
        let method = match action {
            MediaAction::Play => "Play",
            MediaAction::Pause => "Pause",
            MediaAction::Next => "Next",
            MediaAction::Previous => "Previous",
        };
        zbus::block_on(async {
            let bus = connection::Builder::session()
                .method_timeout(TIMEOUT)
                .build()
                .await?;
            bus.call_method(Some(bus_name), PATH, Some(PLAYER), method, &())
                .await?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn player(bus: &str, identity: &str, entry: Option<&str>, status: Status) -> Player {
        Player {
            bus_name: bus.into(),
            identity: identity.into(),
            desktop_entry: entry.map(String::from),
            status,
        }
    }

    fn app(id: &str, name: &str) -> AppEntry {
        AppEntry {
            id: id.into(),
            name: name.into(),
            generic_name: None,
            keywords: vec![],
            path: PathBuf::new(),
        }
    }

    fn buses(picked: Vec<&Player>) -> Vec<&str> {
        picked.iter().map(|p| p.bus_name.as_str()).collect()
    }

    #[test]
    fn prefers_playing_then_paused_then_stopped() {
        let players = [
            player("a", "A", None, Status::Stopped),
            player("b", "B", None, Status::Paused),
            player("c", "C", None, Status::Playing),
        ];
        assert_eq!(buses(pick(&players, None, MediaAction::Next)), ["c"]);
        assert_eq!(buses(pick(&players[..2], None, MediaAction::Play)), ["b"]);
        assert_eq!(buses(pick(&players[..1], None, MediaAction::Play)), ["a"]);
    }

    #[test]
    fn ties_go_to_the_first_bus_name() {
        let players = [
            player("z", "Z", None, Status::Paused),
            player("m", "M", None, Status::Paused),
        ];
        assert_eq!(buses(pick(&players, None, MediaAction::Play)), ["m"]);
    }

    #[test]
    fn pause_returns_every_playing_player() {
        let players = [
            player("a", "A", None, Status::Playing),
            player("b", "B", None, Status::Paused),
            player("c", "C", None, Status::Playing),
        ];
        assert_eq!(buses(pick(&players, None, MediaAction::Pause)), ["a", "c"]);
    }

    #[test]
    fn pause_with_nothing_playing_is_empty() {
        let players = [player("a", "A", None, Status::Paused)];
        assert!(pick(&players, None, MediaAction::Pause).is_empty());
        assert!(pick(&[], None, MediaAction::Next).is_empty());
    }

    #[test]
    fn app_matches_desktop_entry_or_its_last_segment() {
        let players = [
            player("x", "Other", Some("vlc"), Status::Playing),
            player("s", "Spotify", Some("Spotify"), Status::Paused),
        ];
        let spotify = app("com.spotify.Client", "Spotify");
        assert_eq!(
            buses(pick(&players, Some(&spotify), MediaAction::Play)),
            ["s"]
        );
        let vlc = app("vlc", "VLC");
        assert_eq!(buses(pick(&players, Some(&vlc), MediaAction::Play)), ["x"]);
    }

    #[test]
    fn app_matches_identity_when_the_entry_differs() {
        let players = [player("s", "spotify", Some("other"), Status::Playing)];
        let spotify = app("com.spotify.Client", "Spotify");
        assert_eq!(
            buses(pick(&players, Some(&spotify), MediaAction::Next)),
            ["s"]
        );
    }

    #[test]
    fn app_without_a_player_gets_nothing() {
        let players = [player("x", "VLC", Some("vlc"), Status::Playing)];
        let kate = app("org.kde.kate", "Kate");
        assert!(pick(&players, Some(&kate), MediaAction::Pause).is_empty());
        assert!(pick(&players, Some(&kate), MediaAction::Play).is_empty());
    }

    #[test]
    #[ignore = "needs a session bus with a running player"]
    fn manual_list_players() {
        let players = MprisPlayer.players().unwrap();
        println!("{players:#?}");
    }
}
