//! Turns a speech transcript into a command.

use crate::arranger::WindowAction;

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

#[derive(Debug, PartialEq, Eq)]
pub enum Verb {
    Open,
    Close,
    Focus,
    Arrange(WindowAction),
}

/// Said after a close or window verb to mean the focused window, not an app.
const THIS: &[&str] = &["this", "this window", "this one"];

/// What the verb acts on.
#[derive(Debug, PartialEq, Eq)]
pub enum Object {
    /// The spoken app name, still to be matched.
    App(String),
    /// The window that was focused; only with [`Verb::Close`] and [`Verb::Arrange`].
    This,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Command {
    pub verb: Verb,
    pub object: Object,
}

/// The first verb and the words after it, up to "and". `None` if either is missing,
/// or if a move verb has no place at the end.
pub fn parse(transcript: &str) -> Option<Command> {
    let mut words = transcript
        .split_whitespace()
        .map(|word| {
            word.chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
                .to_lowercase()
        })
        .filter(|word| !word.is_empty() && !FILLER.contains(&word.as_str()))
        .peekable();
    let verb = loop {
        let word = words.next()?;
        if word == "go" && words.peek().is_some_and(|next| next == "to") {
            break Some(Verb::Focus);
        }
        if word == "full" && words.next_if(|next| next == "screen").is_some() {
            break Some(Verb::Arrange(WindowAction::Fullscreen));
        }
        if MOVE_VERBS.contains(&word.as_str()) {
            break None;
        }
        if let Some(verb) = verb(&word) {
            break Some(verb);
        }
    };
    if verb == Some(Verb::Focus) {
        words.next_if(|word| FOCUS_LINKS.contains(&word.as_str()));
    }
    let mut rest = words.take_while(|word| word != "and").collect::<Vec<_>>();
    let verb = match verb {
        Some(verb) => verb,
        None => Verb::Arrange(take_place(&mut rest)?),
    };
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
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
