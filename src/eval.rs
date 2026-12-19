//! Scores transcripts against labelled recordings. Takes no launcher, closer or
//! chooser, so it cannot act.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::command::{self, Command, Object, Verb};
use crate::index::AppEntry;
use crate::matcher::{self, Match};

/// The id scored for "this", which names no app.
const THIS_WINDOW: &str = "this window";

/// What summon would do: a verb on one app or the focused window.
#[derive(Debug, PartialEq, Eq)]
pub struct Action {
    pub verb: Verb,
    pub id: String,
}

/// One labelled recording.
#[derive(Debug, PartialEq, Eq)]
pub struct Case {
    pub file: String,
    /// `None` when nothing should happen.
    pub expected: Option<Action>,
}

/// How a transcript compares with its label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    /// Would act on the wrong thing: the only harmful result.
    Wrong,
    /// Ambiguous, so nothing happens without a pick.
    Asks,
    /// No command or no matching app.
    Missed,
}

/// The result for one recording.
#[derive(Debug)]
pub struct Scored {
    pub file: String,
    pub heard: String,
    pub verdict: Verdict,
    pub took: Duration,
}

#[derive(Debug, thiserror::Error)]
pub enum EvalError {
    #[error("invalid labels: {0}")]
    Parse(Box<toml::de::Error>),
    #[error("no labels")]
    Empty,
    #[error("label \"{label}\" of {file} does not name one command and app")]
    Label { file: String, label: String },
}

/// Reads a flat `"file.wav" = "open firefox"` table, in file name order.
pub fn parse_cases(
    toml: &str,
    apps: &[AppEntry],
    aliases: &BTreeMap<String, String>,
) -> Result<Vec<Case>, EvalError> {
    let labels: BTreeMap<String, String> =
        toml::from_str(toml).map_err(|error| EvalError::Parse(Box::new(error)))?;
    if labels.is_empty() {
        return Err(EvalError::Empty);
    }
    labels
        .into_iter()
        .map(|(file, label)| {
            if label.is_empty() {
                return Ok(Case {
                    file,
                    expected: None,
                });
            }
            let action =
                command::parse(&label).and_then(|command| match target(command, apps, aliases) {
                    (verb, Match::Confident(id)) => Some(Action { verb, id }),
                    (_, Match::Ambiguous(_) | Match::None) => None,
                });
            match action {
                Some(action) => Ok(Case {
                    file,
                    expected: Some(action),
                }),
                None => Err(EvalError::Label { file, label }),
            }
        })
        .collect()
}

/// Scores what was heard. `expected` is `None` when nothing should happen.
pub fn judge(
    transcript: &str,
    expected: Option<&Action>,
    apps: &[AppEntry],
    aliases: &BTreeMap<String, String>,
) -> Verdict {
    let nothing = if expected.is_none() {
        Verdict::Ok
    } else {
        Verdict::Missed
    };
    let Some(command) = command::parse(transcript) else {
        return nothing;
    };
    match target(command, apps, aliases) {
        (verb, Match::Confident(id)) => {
            let action = Action { verb, id };
            if expected == Some(&action) {
                Verdict::Ok
            } else {
                Verdict::Wrong
            }
        }
        (_, Match::Ambiguous(_)) => Verdict::Asks,
        (_, Match::None) => nothing,
    }
}

/// The verb of `command` and what its object names.
fn target(
    command: Command,
    apps: &[AppEntry],
    aliases: &BTreeMap<String, String>,
) -> (Verb, Match) {
    let found = match command.object {
        Object::App(name) => matcher::best(&name, apps, aliases),
        Object::This => Match::Confident(THIS_WINDOW.into()),
    };
    (command.verb, found)
}

/// `verdict<TAB>ms<TAB>file<TAB>"heard"`.
pub fn line(scored: &Scored) -> String {
    let verdict = match scored.verdict {
        Verdict::Ok => "ok",
        Verdict::Wrong => "WRONG",
        Verdict::Asks => "asks",
        Verdict::Missed => "missed",
    };
    format!(
        "{verdict}\t{} ms\t{}\t{:?}",
        scored.took.as_millis(),
        scored.file,
        scored.heard
    )
}

/// Counts per verdict and the average time of all recordings.
pub fn summary(all: &[Scored]) -> String {
    let count = |verdict| {
        all.iter()
            .filter(|scored| scored.verdict == verdict)
            .count()
    };
    let total: Duration = all.iter().map(|scored| scored.took).sum();
    let average = total.as_millis() / all.len().max(1) as u128;
    format!(
        "{}/{} ok, {} wrong, {} asks, {} missed, {average} ms average",
        count(Verdict::Ok),
        all.len(),
        count(Verdict::Wrong),
        count(Verdict::Asks),
        count(Verdict::Missed),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps() -> Vec<AppEntry> {
        [
            ("org.kde.kcalc", "KCalc"),
            ("a.fire", "Firewall"),
            ("b.fire", "Firefox"),
        ]
        .map(|(id, name)| AppEntry {
            id: id.into(),
            name: name.into(),
            generic_name: None,
            keywords: Vec::new(),
            path: format!("{id}.desktop").into(),
        })
        .into()
    }

    fn action(verb: Verb, id: &str) -> Option<Action> {
        Some(Action {
            verb,
            id: id.into(),
        })
    }

    fn cases(toml: &str) -> Result<Vec<Case>, EvalError> {
        parse_cases(toml, &apps(), &BTreeMap::new())
    }

    #[test]
    fn labels_resolve_to_actions() {
        let cases =
            cases("\"b.wav\" = \"close kcalc\"\n\"a.wav\" = \"open firefox\"\n\"c.wav\" = \"\"")
                .unwrap();
        let expected = [
            ("a.wav", action(Verb::Open, "b.fire")),
            ("b.wav", action(Verb::Close, "org.kde.kcalc")),
            ("c.wav", None),
        ]
        .map(|(file, expected)| Case {
            file: file.into(),
            expected,
        });
        assert_eq!(cases, expected);
    }

    #[test]
    fn a_label_must_name_one_app() {
        for label in ["open fire", "open zzz", "firefox", " "] {
            let error = cases(&format!("\"a.wav\" = \"{label}\"")).unwrap_err();
            assert!(matches!(error, EvalError::Label { .. }), "{label:?}");
            let message = error.to_string();
            assert!(message.contains("a.wav") && message.contains(label));
        }
    }

    #[test]
    fn labels_must_be_a_filled_table_of_strings() {
        assert!(matches!(cases(""), Err(EvalError::Empty)));
        for toml in ["\"a.wav\" = 1", "a.wav = \"\"", "not toml"] {
            assert!(matches!(cases(toml), Err(EvalError::Parse(_))), "{toml:?}");
        }
    }

    fn verdict(transcript: &str, expected: Option<Action>) -> Verdict {
        judge(transcript, expected.as_ref(), &apps(), &BTreeMap::new())
    }

    #[test]
    fn scores_against_an_expected_action() {
        let firefox = || action(Verb::Open, "b.fire");
        assert_eq!(verdict("Open fire fox.", firefox()), Verdict::Ok);
        assert_eq!(verdict("open kcalc", firefox()), Verdict::Wrong);
        assert_eq!(verdict("close firefox", firefox()), Verdict::Wrong);
        assert_eq!(verdict("open fire", firefox()), Verdict::Asks);
        assert_eq!(verdict("open zzz", firefox()), Verdict::Missed);
        assert_eq!(verdict("hello there", firefox()), Verdict::Missed);
        assert_eq!(verdict("", firefox()), Verdict::Missed);
    }

    #[test]
    fn scores_when_nothing_should_happen() {
        for transcript in ["", "hello there", "open zzz"] {
            assert_eq!(verdict(transcript, None), Verdict::Ok, "{transcript:?}");
        }
        assert_eq!(verdict("open firefox", None), Verdict::Wrong);
        assert_eq!(verdict("open fire", None), Verdict::Asks);
    }

    #[test]
    fn this_is_scored_as_the_focused_window() {
        let close_this = || action(Verb::Close, "this window");
        let labelled = cases("\"a.wav\" = \"close this window\"").unwrap();
        assert_eq!(labelled[0].expected, close_this());
        assert_eq!(verdict("Close this.", close_this()), Verdict::Ok);
        assert_eq!(verdict("close kcalc", close_this()), Verdict::Wrong);
        assert_eq!(verdict("close this", None), Verdict::Wrong);
    }

    #[test]
    fn each_side_is_its_own_action() {
        let label = "\"a.wav\" = \"move firefox to the left\"";
        let left = || cases(label).unwrap().remove(0).expected;
        assert_eq!(verdict("snap firefox left", left()), Verdict::Ok);
        assert_eq!(verdict("move firefox to the right", left()), Verdict::Wrong);
    }

    fn scored(verdict: Verdict, ms: u64) -> Scored {
        Scored {
            file: "a.wav".into(),
            heard: "Open KCalc.".into(),
            verdict,
            took: Duration::from_millis(ms),
        }
    }

    #[test]
    fn a_line_is_tab_separated() {
        assert_eq!(
            line(&scored(Verdict::Wrong, 412)),
            "WRONG\t412 ms\ta.wav\t\"Open KCalc.\""
        );
    }

    #[test]
    fn summary_counts_each_verdict() {
        let all = [
            scored(Verdict::Ok, 100),
            scored(Verdict::Ok, 200),
            scored(Verdict::Wrong, 300),
            scored(Verdict::Missed, 400),
        ];
        assert_eq!(
            summary(&all),
            "2/4 ok, 1 wrong, 0 asks, 1 missed, 250 ms average"
        );
    }
}
