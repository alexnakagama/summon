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

#[derive(Debug, PartialEq, Eq)]
pub struct Command {
    pub verb: Verb,
    pub app: String,
}

/// The first verb and the words after it, up to "and". `None` if either is missing.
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
            break Verb::Focus;
        }
        if word == "full" && words.next_if(|next| next == "screen").is_some() {
            break Verb::Arrange(WindowAction::Fullscreen);
        }
        if let Some(verb) = verb(&word) {
            break verb;
        }
    };
    if verb == Verb::Focus {
        words.next_if(|word| FOCUS_LINKS.contains(&word.as_str()));
    }
    let app = words
        .take_while(|word| word != "and")
        .collect::<Vec<_>>()
        .join(" ");
    (!app.is_empty()).then_some(Command { verb, app })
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
            app: app.into(),
        })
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
