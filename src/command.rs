//! Turns a speech transcript into a command.

use crate::arranger::WindowAction;
use crate::media::MediaAction;
use crate::volume::VolumeAction;

const OPEN_VERBS: &[&str] = &["open", "launch", "start", "run"];
const CLOSE_VERBS: &[&str] = &["close", "quit", "exit", "kill", "stop"];
/// "go" is one too, but only in "go to".
const FOCUS_VERBS: &[&str] = &["switch", "focus", "show"];
const MINIMIZE_VERBS: &[&str] = &["minimize", "minimise", "hide"];
const MAXIMIZE_VERBS: &[&str] = &["maximize", "maximise"];
/// "full" is one too, but only in "full screen".
const FULLSCREEN_VERBS: &[&str] = &["fullscreen"];
const RESTORE_VERBS: &[&str] = &["restore", "unmaximize"];
/// These need a place after the app, as in "move kate to the left".
const MOVE_VERBS: &[&str] = &["move", "put", "send", "snap"];
/// May come before the place.
const PLACE_LINKS: &[&str] = &["to", "on", "onto"];
const PLAY_VERBS: &[&str] = &["play", "resume", "unpause"];
const NEXT_VERBS: &[&str] = &["next", "skip"];
/// Dropped from a media command: "pause the music" names no app.
const MEDIA_WORDS: &[&str] = &["music", "song", "track", "video", "playing", "playback"];
/// Desktop numbers as words; the first is desktop 1.
const NUMBERS: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
];
/// Dropped when it follows a focus verb, as in "switch to" or "show me".
const FOCUS_LINKS: &[&str] = &["to", "on", "me"];
/// Words Whisper commonly hears around a command; dropped wherever they appear.
const FILLER: &[&str] = &[
    "uh", "um", "please", "could", "can", "you", "would", "hey", "summon", "the", "app",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verb {
    Open,
    Close,
    Focus,
    Arrange(WindowAction),
    /// Acts on a media player; the object is an app or [`Object::Default`].
    Media(MediaAction),
    /// Changes the default output; the object is always [`Object::Default`].
    Volume(VolumeAction),
}

/// Said after a close or window verb to mean the focused window, not an app.
const THIS: &[&str] = &["this", "this window", "this one"];

/// What the verb acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Object {
    /// The spoken app name, still to be matched.
    App(String),
    /// The window that was focused; only with [`Verb::Close`] and [`Verb::Arrange`].
    This,
    /// Nothing named: the chosen media player, or the default output.
    Default,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub verb: Verb,
    pub object: Object,
}

/// The lowercase words of `transcript`, without punctuation or filler.
fn tokens(transcript: &str) -> Vec<String> {
    transcript
        .split_whitespace()
        .map(|word| {
            word.chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
                .to_lowercase()
        })
        .filter(|word| !word.is_empty() && !FILLER.contains(&word.as_str()))
        .collect()
}

/// Whether a command can start at `words[at]`: "go" and "full" only as "go to" and "full screen".
fn starts_command(words: &[String], at: usize) -> bool {
    let next = words.get(at + 1).map(String::as_str);
    match words[at].as_str() {
        "go" => next == Some("to"),
        "full" => next == Some("screen"),
        word => {
            MOVE_VERBS.contains(&word) || verb(word).is_some() || volume_phrase(words, at).is_some()
        }
    }
}

fn direction(word: Option<&String>) -> Option<VolumeAction> {
    match word.map(String::as_str) {
        Some("up") => Some(VolumeAction::Up),
        Some("down") => Some(VolumeAction::Down),
        _ => None,
    }
}

/// A volume command at `words[at]` and how many words it takes: "volume up", "turn it down",
/// "turn up the volume", "louder", "mute".
fn volume_phrase(words: &[String], at: usize) -> Option<(VolumeAction, usize)> {
    let next = words.get(at + 1);
    let after = words.get(at + 2);
    let is_target = |word: Option<&String>| word.is_some_and(|w| w == "volume" || w == "it");
    match words[at].as_str() {
        "louder" => Some((VolumeAction::Up, 1)),
        "quieter" | "softer" => Some((VolumeAction::Down, 1)),
        "mute" => Some((VolumeAction::Mute, 1)),
        "unmute" => Some((VolumeAction::Unmute, 1)),
        "volume" => direction(next).map(|action| (action, 2)),
        "turn" => {
            if let Some(action) = direction(next) {
                Some((action, if is_target(after) { 3 } else { 2 }))
            } else if is_target(next) {
                direction(after).map(|action| (action, 3))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Every command in the transcript, in order, split at "and", "then" or "and then" when a
/// command verb follows. `None` if any part is incomplete. Never returns an empty list.
/// "it" stands for the object of the command before it.
pub fn parse_all(transcript: &str) -> Option<Vec<Command>> {
    let mut words = tokens(transcript);
    while words
        .last()
        .is_some_and(|word| word == "and" || word == "then")
    {
        words.pop();
    }
    let mut commands: Vec<Command> = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while at <= words.len() {
        let connector = if at == words.len() {
            Some(0)
        } else {
            let then = words[at] == "and" && words.get(at + 1).is_some_and(|w| w == "then");
            if then && at + 2 < words.len() && starts_command(&words, at + 2) {
                Some(2)
            } else if (words[at] == "and" || words[at] == "then")
                && at + 1 < words.len()
                && starts_command(&words, at + 1)
            {
                Some(1)
            } else {
                None
            }
        };
        let Some(skip) = connector else {
            at += 1;
            continue;
        };
        let mut command = parse_part(&words[start..at])?;
        if let (Object::App(name), Some(previous)) = (&command.object, commands.last())
            && name == "it"
        {
            command.object = previous.object.clone();
            let fits = match command.object {
                Object::This => matches!(command.verb, Verb::Close | Verb::Arrange(_)),
                Object::Default => matches!(command.verb, Verb::Media(_) | Verb::Volume(_)),
                Object::App(_) => true,
            };
            if !fits {
                return None;
            }
        }
        commands.push(command);
        at += skip.max(1);
        start = at;
    }
    Some(commands)
}

/// One command from the words between two connectors, skipping words before its verb.
fn parse_part(words: &[String]) -> Option<Command> {
    let mut at = 0;
    let verb = loop {
        let word = words.get(at)?;
        if let Some((action, used)) = volume_phrase(words, at) {
            return (at + used == words.len()).then_some(Command {
                verb: Verb::Volume(action),
                object: Object::Default,
            });
        }
        if starts_command(words, at) {
            if word == "go" || word == "full" {
                at += 1;
                if word == "full" {
                    at += 1;
                    break Some(Verb::Arrange(WindowAction::Fullscreen));
                }
                break Some(Verb::Focus);
            }
            at += 1;
            break verb(word);
        }
        at += 1;
    };
    if verb == Some(Verb::Focus)
        && words
            .get(at)
            .is_some_and(|w| FOCUS_LINKS.contains(&w.as_str()))
    {
        at += 1;
    }
    let mut rest = words[at..].to_vec();
    let verb = match verb {
        Some(verb) => verb,
        None => Verb::Arrange(take_place(&mut rest)?),
    };
    let verb = match verb {
        Verb::Close
            if rest
                .first()
                .is_some_and(|w| MEDIA_WORDS.contains(&w.as_str())) =>
        {
            Verb::Media(MediaAction::Pause)
        }
        verb => verb,
    };
    if matches!(verb, Verb::Media(_)) {
        rest.retain(|word| !MEDIA_WORDS.contains(&word.as_str()));
        if rest.first().is_some_and(|w| w == "on" || w == "in") {
            rest.remove(0);
        }
        let object = if rest.is_empty() {
            Object::Default
        } else {
            Object::App(rest.join(" "))
        };
        return Some(Command { verb, object });
    }
    let name = rest.join(" ");
    if name.is_empty() {
        return None;
    }
    let acts_on_windows = matches!(verb, Verb::Close | Verb::Arrange(_));
    let object = if acts_on_windows && THIS.contains(&name.as_str()) {
        Object::This
    } else {
        Object::App(name)
    };
    Some(Command { verb, object })
}

/// Removes the place from the end of `words`, along with the link before it.
fn take_place(words: &mut Vec<String>) -> Option<WindowAction> {
    let side = words
        .pop_if(|word| word == "side" || word == "half")
        .is_some();
    let last = words.pop()?;
    let place = if !side
        && words
            .pop_if(|word| word == "desktop" || word == "workspace")
            .is_some()
    {
        // Whisper likely writes "two" as "to" or "too", and "four" as "for".
        destination(match last.as_str() {
            "to" | "too" => "2",
            "for" => "4",
            number => number,
        })
        .filter(|place| matches!(place, WindowAction::MoveToDesktop(_)))?
    } else {
        destination(&last).filter(|place| !matches!(place, WindowAction::MoveToDesktop(_)))?
    };
    words.pop_if(|word| PLACE_LINKS.contains(&word.as_str()));
    Some(place)
}

/// A place on its own: "left", "right", or a desktop number as digits or a word.
pub fn destination(text: &str) -> Option<WindowAction> {
    match text {
        "left" => Some(WindowAction::TileLeft),
        "right" => Some(WindowAction::TileRight),
        _ => NUMBERS
            .iter()
            .zip(1..)
            .find_map(|(word, number)| (*word == text).then_some(number))
            .or_else(|| text.parse().ok())
            .filter(|&number| number > 0)
            .map(WindowAction::MoveToDesktop),
    }
}

fn verb(word: &str) -> Option<Verb> {
    if OPEN_VERBS.contains(&word) {
        Some(Verb::Open)
    } else if CLOSE_VERBS.contains(&word) {
        Some(Verb::Close)
    } else if FOCUS_VERBS.contains(&word) {
        Some(Verb::Focus)
    } else if MINIMIZE_VERBS.contains(&word) {
        Some(Verb::Arrange(WindowAction::Minimize))
    } else if MAXIMIZE_VERBS.contains(&word) {
        Some(Verb::Arrange(WindowAction::Maximize))
    } else if FULLSCREEN_VERBS.contains(&word) {
        Some(Verb::Arrange(WindowAction::Fullscreen))
    } else if RESTORE_VERBS.contains(&word) {
        Some(Verb::Arrange(WindowAction::Restore))
    } else if PLAY_VERBS.contains(&word) {
        Some(Verb::Media(MediaAction::Play))
    } else if word == "pause" {
        Some(Verb::Media(MediaAction::Pause))
    } else if NEXT_VERBS.contains(&word) {
        Some(Verb::Media(MediaAction::Next))
    } else if word == "previous" {
        Some(Verb::Media(MediaAction::Previous))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first command of a transcript.
    fn parse(transcript: &str) -> Option<Command> {
        parse_all(transcript)?.into_iter().next()
    }

    fn command(verb: Verb, app: &str) -> Option<Command> {
        Some(Command {
            verb,
            object: Object::App(app.into()),
        })
    }

    fn on_this(verb: Verb) -> Option<Command> {
        Some(Command {
            verb,
            object: Object::This,
        })
    }

    #[test]
    fn this_means_the_focused_window() {
        for spoken in [
            "this",
            "this window",
            "this one",
            "this app",
            "the this, please",
        ] {
            assert_eq!(
                parse(&format!("close {spoken}")),
                on_this(Verb::Close),
                "{spoken:?}"
            );
        }
        for (spoken, action) in [
            ("minimize", WindowAction::Minimize),
            ("maximize", WindowAction::Maximize),
            ("full screen", WindowAction::Fullscreen),
            ("restore", WindowAction::Restore),
        ] {
            assert_eq!(
                parse(&format!("{spoken} this")),
                on_this(Verb::Arrange(action)),
                "{spoken:?}"
            );
        }
        assert_eq!(parse("Close this and open kate"), on_this(Verb::Close));
    }

    #[test]
    fn a_longer_name_or_another_verb_is_an_app() {
        assert_eq!(parse("open this"), command(Verb::Open, "this"));
        assert_eq!(parse("switch to this"), command(Verb::Focus, "this"));
        assert_eq!(
            parse("close this editor"),
            command(Verb::Close, "this editor")
        );
    }

    #[test]
    fn ignores_case_and_punctuation() {
        assert_eq!(parse("Open, Firefox!"), command(Verb::Open, "firefox"));
        assert_eq!(parse("CLOSE KCalc."), command(Verb::Close, "kcalc"));
    }

    #[test]
    fn drops_filler_words() {
        assert_eq!(
            parse("Uh, hey summon, could you open the Firefox app, please?"),
            command(Verb::Open, "firefox")
        );
        assert_eq!(
            parse("um can you would you close Firefox"),
            command(Verb::Close, "firefox")
        );
    }

    #[test]
    fn knows_every_synonym() {
        for word in ["open", "launch", "start", "run"] {
            assert_eq!(parse(&format!("{word} kate")), command(Verb::Open, "kate"));
        }
        for word in ["close", "quit", "exit", "kill", "stop"] {
            assert_eq!(parse(&format!("{word} kate")), command(Verb::Close, "kate"));
        }
    }

    #[test]
    fn knows_every_focus_form() {
        for spoken in [
            "switch",
            "switch to",
            "focus",
            "focus on",
            "show",
            "show me",
            "go to",
        ] {
            assert_eq!(
                parse(&format!("{spoken} kate")),
                command(Verb::Focus, "kate"),
                "{spoken:?}"
            );
        }
    }

    #[test]
    fn knows_every_window_form() {
        use WindowAction::{Fullscreen, Maximize, Minimize, Restore};
        for (spoken, action) in [
            ("minimize", Minimize),
            ("minimise", Minimize),
            ("hide", Minimize),
            ("maximize", Maximize),
            ("maximise", Maximize),
            ("fullscreen", Fullscreen),
            ("full screen", Fullscreen),
            ("Full-screen", Fullscreen),
            ("restore", Restore),
            ("unmaximize", Restore),
        ] {
            assert_eq!(
                parse(&format!("{spoken} kate")),
                command(Verb::Arrange(action), "kate"),
                "{spoken:?}"
            );
        }
    }

    #[test]
    fn knows_every_move_form() {
        use WindowAction::{MoveToDesktop, TileLeft, TileRight};
        for (spoken, action) in [
            ("move kate to the left", TileLeft),
            ("put kate on the right", TileRight),
            ("send kate onto the left side", TileLeft),
            ("snap kate right half", TileRight),
            ("move kate left", TileLeft),
            ("move kate to desktop two", MoveToDesktop(2)),
            ("send kate to workspace 3", MoveToDesktop(3)),
            ("put kate on desktop one", MoveToDesktop(1)),
            ("move kate desktop ten", MoveToDesktop(10)),
            ("move kate to desktop to", MoveToDesktop(2)),
            ("move kate to desktop too", MoveToDesktop(2)),
            ("move kate to desktop for", MoveToDesktop(4)),
            ("move kate to the left and close spotify", TileLeft),
        ] {
            assert_eq!(
                parse(spoken),
                command(Verb::Arrange(action), "kate"),
                "{spoken:?}"
            );
        }
        assert_eq!(
            parse("Move this window to the left."),
            on_this(Verb::Arrange(TileLeft))
        );
    }

    #[test]
    fn a_move_needs_a_name_and_a_place() {
        for transcript in [
            "move kate",
            "move to the left",
            "move left",
            "move this",
            "move kate to",
            "move kate to desktop",
            "move kate to desktop zero",
            "move kate to desktop 0",
            "move kate to desktop left",
            "move kate to two",
            "move kate to side",
            "move kate to desktop two side",
            "move kate and put it left",
        ] {
            assert_eq!(parse(transcript), None, "{transcript:?}");
        }
    }

    #[test]
    fn a_place_after_another_verb_is_part_of_the_name() {
        assert_eq!(
            parse("maximize firefox to the left"),
            command(Verb::Arrange(WindowAction::Maximize), "firefox to left")
        );
        assert_eq!(parse("open move"), command(Verb::Open, "move"));
    }

    #[test]
    fn a_destination_is_a_side_or_a_desktop() {
        assert_eq!(destination("left"), Some(WindowAction::TileLeft));
        assert_eq!(destination("right"), Some(WindowAction::TileRight));
        assert_eq!(destination("2"), Some(WindowAction::MoveToDesktop(2)));
        assert_eq!(destination("two"), Some(WindowAction::MoveToDesktop(2)));
        for text in ["0", "up", "to", "256", ""] {
            assert_eq!(destination(text), None, "{text:?}");
        }
    }

    #[test]
    fn full_is_a_verb_only_before_screen() {
        assert_eq!(parse("full kate"), None);
        assert_eq!(parse("open full kate"), command(Verb::Open, "full kate"));
    }

    #[test]
    fn go_alone_is_not_a_verb() {
        assert_eq!(parse("go open firefox"), command(Verb::Open, "firefox"));
        assert_eq!(parse("go firefox"), None);
    }

    #[test]
    fn links_are_dropped_only_after_focus_verbs() {
        assert_eq!(parse("open me"), command(Verb::Open, "me"));
        assert_eq!(parse("switch to on"), command(Verb::Focus, "on"));
    }

    #[test]
    fn leaves_split_names_for_the_matcher() {
        assert_eq!(parse("open fire fox"), command(Verb::Open, "fire fox"));
    }

    #[test]
    fn cuts_at_and() {
        assert_eq!(
            parse("open firefox and close spotify"),
            command(Verb::Open, "firefox")
        );
    }

    #[test]
    fn rejects_incomplete_commands() {
        for transcript in [
            "firefox",
            "open",
            "please open the app",
            "switch to",
            "go to",
            "",
            "  ",
            "...",
        ] {
            assert_eq!(parse(transcript), None, "{transcript:?}");
        }
    }

    fn all(transcript: &str) -> Vec<(Verb, Object)> {
        parse_all(transcript)
            .unwrap_or_default()
            .into_iter()
            .map(|c| (c.verb, c.object))
            .collect()
    }

    fn app(verb: Verb, name: &str) -> (Verb, Object) {
        (verb, Object::App(name.into()))
    }

    #[test]
    fn chains_split_at_a_connector_before_a_verb() {
        let expected = vec![app(Verb::Close, "spotify"), app(Verb::Focus, "kate")];
        for spoken in [
            "close spotify and switch to kate",
            "close spotify then switch to kate",
            "Close Spotify, and then go to Kate.",
        ] {
            assert_eq!(all(spoken), expected, "{spoken:?}");
        }
        assert_eq!(all("close spotify and"), vec![app(Verb::Close, "spotify")]);
        assert_eq!(all("open kate and then"), vec![app(Verb::Open, "kate")]);
    }

    #[test]
    fn names_with_and_stay_whole() {
        assert_eq!(
            all("open tom and jerry"),
            vec![app(Verb::Open, "tom and jerry")]
        );
        assert_eq!(
            all("open tom and jerry and close kate"),
            vec![app(Verb::Open, "tom and jerry"), app(Verb::Close, "kate")]
        );
    }

    #[test]
    fn go_and_full_start_a_part_only_as_a_phrase() {
        assert_eq!(
            all("open kate and go to firefox and full screen it"),
            vec![
                app(Verb::Open, "kate"),
                app(Verb::Focus, "firefox"),
                app(Verb::Arrange(WindowAction::Fullscreen), "firefox"),
            ]
        );
        assert_eq!(all("open kate and go firefox").len(), 1);
        assert_eq!(
            all("open kate and full")[0],
            app(Verb::Open, "kate and full")
        );
    }

    #[test]
    fn it_is_the_previous_object() {
        assert_eq!(
            all("open firefox and move it to the left"),
            vec![
                app(Verb::Open, "firefox"),
                app(Verb::Arrange(WindowAction::TileLeft), "firefox"),
            ]
        );
        assert_eq!(
            all("close this and maximize it"),
            vec![
                (Verb::Close, Object::This),
                (Verb::Arrange(WindowAction::Maximize), Object::This),
            ]
        );
        assert_eq!(parse_all("close this and open it"), None);
        assert_eq!(parse_all("close this and switch to it"), None);
        assert_eq!(all("open it"), vec![app(Verb::Open, "it")]);
    }

    #[test]
    fn one_bad_part_spoils_the_chain() {
        for spoken in [
            "move kate and put it left",
            "open kate and move it",
            "open kate and close",
            "",
            "and",
        ] {
            assert_eq!(parse_all(spoken), None, "{spoken:?}");
        }
    }

    fn default(verb: Verb) -> (Verb, Object) {
        (verb, Object::Default)
    }

    #[test]
    fn knows_every_media_form() {
        use MediaAction::{Next, Pause, Play, Previous};
        for (spoken, action) in [
            ("play", Play),
            ("resume", Play),
            ("unpause the music", Play),
            ("pause", Pause),
            ("pause the song", Pause),
            ("stop the music", Pause),
            ("stop playing", Pause),
            ("next", Next),
            ("next song", Next),
            ("skip track", Next),
            ("previous", Previous),
            ("previous track", Previous),
        ] {
            assert_eq!(
                all(spoken),
                vec![default(Verb::Media(action))],
                "{spoken:?}"
            );
        }
        assert_eq!(parse("stop"), None);
    }

    #[test]
    fn a_media_command_may_name_an_app() {
        for spoken in [
            "pause spotify",
            "pause the music on spotify",
            "pause in spotify",
        ] {
            assert_eq!(
                all(spoken),
                vec![app(Verb::Media(MediaAction::Pause), "spotify")],
                "{spoken:?}"
            );
        }
        assert_eq!(
            all("play music on firefox"),
            vec![app(Verb::Media(MediaAction::Play), "firefox")]
        );
    }

    #[test]
    fn knows_every_volume_form() {
        use VolumeAction::{Down, Mute, Unmute, Up};
        for (spoken, action) in [
            ("volume up", Up),
            ("volume down", Down),
            ("turn the volume up", Up),
            ("turn it down", Down),
            ("turn up the volume", Up),
            ("turn down", Down),
            ("louder", Up),
            ("quieter", Down),
            ("softer", Down),
            ("mute", Mute),
            ("unmute", Unmute),
        ] {
            assert_eq!(
                all(spoken),
                vec![default(Verb::Volume(action))],
                "{spoken:?}"
            );
        }
        for spoken in ["volume", "volume up firefox", "turn it", "turn firefox up"] {
            assert_eq!(parse_all(spoken), None, "{spoken:?}");
        }
    }

    #[test]
    fn media_and_volume_chain() {
        assert_eq!(
            all("pause music and open kate then mute"),
            vec![
                default(Verb::Media(MediaAction::Pause)),
                app(Verb::Open, "kate"),
                default(Verb::Volume(VolumeAction::Mute)),
            ]
        );
        assert_eq!(
            all("play music and pause it"),
            vec![
                default(Verb::Media(MediaAction::Play)),
                default(Verb::Media(MediaAction::Pause)),
            ]
        );
        assert_eq!(
            all("open spotify and play it"),
            vec![
                app(Verb::Open, "spotify"),
                app(Verb::Media(MediaAction::Play), "spotify"),
            ]
        );
        assert_eq!(parse_all("pause and open it"), None);
        assert_eq!(parse_all("close this and pause it"), None);
    }
}
