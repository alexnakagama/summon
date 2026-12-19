//! What each subcommand does, independent of argument parsing.

use std::collections::BTreeMap;

use crate::active::ActiveWindow;
use crate::arranger::{Arranged, WindowAction, WindowArranger};
use crate::chooser::Chooser;
use crate::closer::{CloseError, Target, UnitKiller, WindowCloser};
use crate::command::{self, Object, Verb};
use crate::focuser::WindowFocuser;
use crate::index::AppEntry;
use crate::launcher::Launcher;
use crate::matcher::{self, Match};
use crate::stt::Transcriber;
use crate::vad::End;

/// Exit codes; 2 is left to clap for usage errors.
pub const OK: u8 = 0;
pub const FAILED: u8 = 1;
pub const NO_MATCH: u8 = 3;
pub const AMBIGUOUS: u8 = 4;
pub const UNRECOGNIZED: u8 = 5;
/// The daemon lost its socket. Not [`FAILED`], so systemd restarts it.
pub const SOCKET_LOST: u8 = 6;

#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub code: u8,
    pub message: String,
}

impl Outcome {
    fn new(code: u8, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

pub fn open(
    query: &str,
    apps: &[AppEntry],
    aliases: &BTreeMap<String, String>,
    launcher: &dyn Launcher,
) -> Outcome {
    match resolve(query, apps, aliases) {
        Ok(app) => open_app(app, launcher),
        Err(unresolved) => unresolved.outcome,
    }
}

fn open_app(app: &AppEntry, launcher: &dyn Launcher) -> Outcome {
    match launcher.launch(&app.id) {
        Ok(()) => Outcome::new(OK, format!("Opening {}", app.name)),
        Err(error) => Outcome::new(FAILED, format!("Cannot open {}: {error}", app.name)),
    }
}

pub fn close(
    query: &str,
    apps: &[AppEntry],
    aliases: &BTreeMap<String, String>,
    windows: &dyn WindowCloser,
    units: &dyn UnitKiller,
) -> Outcome {
    match resolve(query, apps, aliases) {
        Ok(app) => close_app(app, windows, units),
        Err(unresolved) => unresolved.outcome,
    }
}

fn close_app(app: &AppEntry, windows: &dyn WindowCloser, units: &dyn UnitKiller) -> Outcome {
    let name = &app.name;
    let unavailable = match windows.close_windows(Target::App(&app.id)) {
        Ok(0) => None,
        Ok(count) => {
            let plural = if count == 1 { "" } else { "s" };
            return Outcome::new(OK, format!("Closing {name} ({count} window{plural})"));
        }
        Err(error @ CloseError::Unavailable(_)) => Some(error),
        // KWin may have acted already, and SIGTERM could discard a "save changes?" prompt.
        Err(error) => return Outcome::new(FAILED, format!("Cannot close {name}: {error}")),
    };
    match (units.terminate_units(&app.id), unavailable) {
        (Ok(0), None) => Outcome::new(FAILED, format!("{name} is not running")),
        (Ok(0), Some(error)) => Outcome::new(FAILED, format!("Cannot close {name}: {error}")),
        (Ok(_), _) => Outcome::new(OK, format!("Asked {name} to quit")),
        (Err(error), _) => Outcome::new(FAILED, format!("Cannot close {name}: {error}")),
    }
}

pub fn focus(
    query: &str,
    apps: &[AppEntry],
    aliases: &BTreeMap<String, String>,
    focuser: &dyn WindowFocuser,
) -> Outcome {
    match resolve(query, apps, aliases) {
        Ok(app) => focus_app(app, focuser),
        Err(unresolved) => unresolved.outcome,
    }
}

fn focus_app(app: &AppEntry, focuser: &dyn WindowFocuser) -> Outcome {
    let name = &app.name;
    match focuser.focus_window(&app.id) {
        Ok(true) => Outcome::new(OK, format!("Switching to {name}")),
        Ok(false) => Outcome::new(FAILED, format!("{name} is not running")),
        Err(error) => Outcome::new(FAILED, format!("Cannot switch to {name}: {error}")),
    }
}

pub fn arrange(
    query: &str,
    apps: &[AppEntry],
    aliases: &BTreeMap<String, String>,
    action: WindowAction,
    arranger: &dyn WindowArranger,
) -> Outcome {
    match resolve(query, apps, aliases) {
        Ok(app) => arrange_app(app, action, arranger),
        Err(unresolved) => unresolved.outcome,
    }
}

fn arrange_app(app: &AppEntry, action: WindowAction, arranger: &dyn WindowArranger) -> Outcome {
    arrange_target(&app.name, Target::App(&app.id), action, arranger)
}

/// `name` is what the messages call `target`.
fn arrange_target(
    name: &str,
    target: Target,
    action: WindowAction,
    arranger: &dyn WindowArranger,
) -> Outcome {
    let (verb, doing, done) = match action {
        WindowAction::Minimize => ("minimize", format!("Minimizing {name}"), "minimized"),
        WindowAction::Maximize => ("maximize", format!("Maximizing {name}"), "maximized"),
        WindowAction::Fullscreen => (
            "full screen",
            format!("Making {name} full screen"),
            "made full screen",
        ),
        WindowAction::Restore => ("restore", format!("Restoring {name}"), "restored"),
        WindowAction::TileLeft => ("move", format!("Moving {name} to the left"), "moved"),
        WindowAction::TileRight => ("move", format!("Moving {name} to the right"), "moved"),
        WindowAction::MoveToDesktop(number) => (
            "move",
            format!("Moving {name} to desktop {number}"),
            "moved",
        ),
    };
    match arranger.arrange(target, action) {
        Ok(Arranged::Done) => Outcome::new(OK, doing),
        Ok(Arranged::NotRunning) => {
            let gone = match target {
                Target::App(_) => "is not running",
                Target::Window(_) => "is no longer open",
            };
            Outcome::new(FAILED, format!("{name} {gone}"))
        }
        Ok(Arranged::Unsupported) => Outcome::new(FAILED, format!("{name} can't be {done}")),
        Ok(Arranged::NoSuchDesktop) => {
            // Only `MoveToDesktop` gets this answer.
            let desktop = match action {
                WindowAction::MoveToDesktop(number) => format!(" {number}"),
                _ => String::new(),
            };
            Outcome::new(FAILED, format!("There is no desktop{desktop}"))
        }
        Err(error) => Outcome::new(FAILED, format!("Cannot {verb} {name}: {error}")),
    }
}

/// Runs `verb` on the window that had focus. Never sends SIGTERM and never asks.
fn act_on_this(
    verb: Verb,
    this: Result<Option<ActiveWindow>, CloseError>,
    apps: &[AppEntry],
    windows: &dyn WindowCloser,
    arranger: &dyn WindowArranger,
) -> Outcome {
    let no_window = || Outcome::new(FAILED, "No window to act on");
    let active = match this {
        Ok(Some(active)) => active,
        Ok(None) => return no_window(),
        Err(error) => {
            return Outcome::new(FAILED, format!("Cannot find the focused window: {error}"));
        }
    };
    let name = apps
        .iter()
        .find(|app| app.id == active.app_id)
        .map_or("this window", |app| &app.name);
    let target = Target::Window(&active.window);
    match verb {
        Verb::Close => match windows.close_windows(target) {
            Ok(0) => Outcome::new(FAILED, format!("{name} is no longer open")),
            Ok(_) => Outcome::new(OK, format!("Closing {name}")),
            Err(error) => Outcome::new(FAILED, format!("Cannot close {name}: {error}")),
        },
        Verb::Arrange(action) => arrange_target(name, target, action, arranger),
        // `command::parse` never pairs these with `Object::This`.
        Verb::Open | Verb::Focus => no_window(),
    }
}

/// Parses a speech transcript and runs the command in it, if there is one.
/// `this` is the window that had focus, used only when the command says "this".
/// When the app name is ambiguous, `chooser` is asked which one was meant.
#[expect(
    clippy::too_many_arguments,
    reason = "one per side effect, faked in tests"
)]
pub fn say(
    transcript: &str,
    apps: &[AppEntry],
    aliases: &BTreeMap<String, String>,
    launcher: &dyn Launcher,
    windows: &dyn WindowCloser,
    units: &dyn UnitKiller,
    focuser: &dyn WindowFocuser,
    arranger: &dyn WindowArranger,
    chooser: &dyn Chooser,
    this: Result<Option<ActiveWindow>, CloseError>,
) -> Outcome {
    let Some(command) = command::parse(transcript) else {
        return Outcome::new(
            UNRECOGNIZED,
            format!("Didn't catch a command in \"{transcript}\""),
        );
    };
    let query = match &command.object {
        Object::App(query) => query,
        Object::This => return act_on_this(command.verb, this, apps, windows, arranger),
    };
    let app = match resolve(query, apps, aliases) {
        Ok(app) => app,
        Err(Unresolved {
            outcome,
            candidates,
        }) => {
            if candidates.is_empty() {
                return outcome;
            }
            let verb = match command.verb {
                Verb::Open => "Open",
                Verb::Close => "Close",
                Verb::Focus => "Switch to",
                Verb::Arrange(WindowAction::Minimize) => "Minimize",
                Verb::Arrange(WindowAction::Maximize) => "Maximize",
                Verb::Arrange(WindowAction::Fullscreen) => "Full screen",
                Verb::Arrange(WindowAction::Restore) => "Restore",
                Verb::Arrange(
                    WindowAction::TileLeft
                    | WindowAction::TileRight
                    | WindowAction::MoveToDesktop(_),
                ) => "Move",
            };
            let question = format!("{verb} which app for \"{query}\"?");
            let picked = chooser.choose(&question, &candidates);
            match picked.and_then(|index| candidates.get(index)) {
                Some(app) => app,
                None => return outcome,
            }
        }
    };
    match command.verb {
        Verb::Open => open_app(app, launcher),
        Verb::Close => close_app(app, windows, units),
        Verb::Focus => focus_app(app, focuser),
        Verb::Arrange(action) => arrange_app(app, action, arranger),
    }
}

/// The samples worth transcribing, or the outcome when the recording holds no speech.
pub fn utterance(samples: Vec<f32>, end: End) -> Result<Vec<f32>, Outcome> {
    match end {
        End::NoSpeech => Err(Outcome::new(UNRECOGNIZED, "Didn't hear anything")),
        End::Silence | End::MaxLength => Ok(samples),
    }
}

/// The words spoken in `samples`, or the outcome explaining why there are none.
pub fn hear(
    samples: &[f32],
    transcriber: &dyn Transcriber,
    prompt: &str,
) -> Result<String, Outcome> {
    let text = transcriber
        .transcribe(samples, prompt)
        .map_err(|error| Outcome::new(FAILED, error.to_string()))?;
    let text = strip_tags(&text);
    if text.is_empty() {
        return Err(Outcome::new(UNRECOGNIZED, "Didn't hear anything"));
    }
    Ok(text)
}

/// Drops whisper's non-speech tags, such as `[BLANK_AUDIO]` and `(music)`.
fn strip_tags(text: &str) -> String {
    let mut depth = 0u32;
    let spoken: String = text
        .chars()
        .filter(|&c| match c {
            '[' | '(' => {
                depth += 1;
                false
            }
            ']' | ')' => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => depth == 0,
        })
        .collect();
    spoken.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One `id<TAB>name` line per app, sorted by name.
pub fn list(apps: &[AppEntry]) -> String {
    let mut apps: Vec<_> = apps.iter().collect();
    apps.sort_by_key(|app| (app.name.to_lowercase(), &app.id));
    apps.iter()
        .map(|app| format!("{}\t{}\n", app.id, app.name))
        .collect()
}

/// Why a query did not name a single app.
struct Unresolved<'a> {
    outcome: Outcome,
    /// The apps the query could mean; empty unless it was ambiguous.
    candidates: Vec<&'a AppEntry>,
}

/// The single app meant by `query`, or the outcome explaining why nothing is done.
fn resolve<'a>(
    query: &str,
    apps: &'a [AppEntry],
    aliases: &BTreeMap<String, String>,
) -> Result<&'a AppEntry, Unresolved<'a>> {
    let find = |id: &str| apps.iter().find(|app| app.id == id);
    let no_match = || Unresolved {
        outcome: Outcome::new(NO_MATCH, format!("No app matches \"{query}\"")),
        candidates: Vec::new(),
    };
    match matcher::best(query, apps, aliases) {
        Match::Confident(id) => find(&id).ok_or_else(no_match),
        Match::Ambiguous(ids) => {
            let candidates: Vec<_> = ids.iter().filter_map(|id| find(id)).collect();
            let closest: Vec<_> = candidates
                .iter()
                .map(|app| format!("{} ({})", app.name, app.id))
                .collect();
            Err(Unresolved {
                outcome: Outcome::new(
                    AMBIGUOUS,
                    format!(
                        "Not sure what \"{query}\" means. Closest: {}",
                        closest.join(", ")
                    ),
                ),
                candidates,
            })
        }
        Match::None => Err(no_match()),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::time::Duration;

    use super::*;
    use crate::launcher::LaunchError;
    use crate::stt::SttError;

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

    #[derive(Default)]
    struct FakeLauncher(RefCell<Vec<String>>);

    impl Launcher for FakeLauncher {
        fn launch(&self, id: &str) -> Result<(), LaunchError> {
            self.0.borrow_mut().push(id.to_owned());
            Ok(())
        }
    }

    struct FakeWindows(Cell<Option<Result<u32, CloseError>>>);

    impl WindowCloser for FakeWindows {
        fn close_windows(&self, _: Target) -> Result<u32, CloseError> {
            self.0.take().expect("called once")
        }
    }

    struct FakeUnits {
        running: u32,
        calls: Cell<u32>,
    }

    impl UnitKiller for FakeUnits {
        fn terminate_units(&self, _: &str) -> Result<u32, CloseError> {
            self.calls.set(self.calls.get() + 1);
            Ok(self.running)
        }
    }

    /// Records the ids asked for and answers that they are `running`.
    #[derive(Default)]
    struct FakeFocuser {
        running: bool,
        focused: RefCell<Vec<String>>,
    }

    impl WindowFocuser for FakeFocuser {
        fn focus_window(&self, id: &str) -> Result<bool, CloseError> {
            self.focused.borrow_mut().push(id.to_owned());
            Ok(self.running)
        }
    }

    struct BrokenFocuser;

    impl WindowFocuser for BrokenFocuser {
        fn focus_window(&self, _: &str) -> Result<bool, CloseError> {
            Err(unavailable())
        }
    }

    /// Records what was asked for and always answers `answer`.
    struct FakeArranger {
        answer: Arranged,
        arranged: RefCell<Vec<(String, WindowAction)>>,
    }

    impl FakeArranger {
        fn new(answer: Arranged) -> Self {
            Self {
                answer,
                arranged: RefCell::default(),
            }
        }
    }

    impl WindowArranger for FakeArranger {
        fn arrange(&self, target: Target, action: WindowAction) -> Result<Arranged, CloseError> {
            let (Target::App(id) | Target::Window(id)) = target;
            self.arranged.borrow_mut().push((id.to_owned(), action));
            Ok(self.answer)
        }
    }

    struct BrokenArranger;

    impl WindowArranger for BrokenArranger {
        fn arrange(&self, _: Target, _: WindowAction) -> Result<Arranged, CloseError> {
            Err(unavailable())
        }
    }

    /// Returns the exit code and how often the SIGTERM fallback ran.
    fn close_with(windows: Result<u32, CloseError>, running: u32) -> (u8, u32) {
        let units = FakeUnits {
            running,
            calls: Cell::new(0),
        };
        let windows = FakeWindows(Cell::new(Some(windows)));
        let outcome = close("kcalc", &apps(), &BTreeMap::new(), &windows, &units);
        (outcome.code, units.calls.get())
    }

    fn unavailable() -> CloseError {
        CloseError::Unavailable("gone".into())
    }

    #[test]
    fn opens_the_matched_app() {
        let launcher = FakeLauncher::default();
        let outcome = open("kcalc", &apps(), &BTreeMap::new(), &launcher);
        assert_eq!(outcome, Outcome::new(OK, "Opening KCalc"));
        assert_eq!(*launcher.0.borrow(), ["org.kde.kcalc"]);
    }

    #[test]
    fn unclear_names_do_nothing() {
        let launcher = FakeLauncher::default();
        let outcome = open("fire", &apps(), &BTreeMap::new(), &launcher);
        assert_eq!(outcome.code, AMBIGUOUS);
        assert!(outcome.message.contains("Firefox (b.fire)"));
        let outcome = open("zzz", &apps(), &BTreeMap::new(), &launcher);
        assert_eq!(outcome.code, NO_MATCH);
        assert!(launcher.0.borrow().is_empty());
    }

    #[test]
    fn sigterm_only_without_windows_or_kwin() {
        assert_eq!(close_with(Ok(1), 1), (OK, 0));
        assert_eq!(close_with(Ok(0), 1), (OK, 1));
        assert_eq!(close_with(Ok(0), 0), (FAILED, 1));
        assert_eq!(close_with(Err(unavailable()), 1), (OK, 1));
        assert_eq!(close_with(Err(unavailable()), 0), (FAILED, 1));
        let silent = CloseError::NoReply(Duration::from_secs(2));
        assert_eq!(close_with(Err(silent), 1), (FAILED, 0));
    }

    fn say_with(transcript: &str, windows: &FakeWindows) -> (Outcome, Vec<String>) {
        let launcher = FakeLauncher::default();
        let units = FakeUnits {
            running: 0,
            calls: Cell::new(0),
        };
        let outcome = say(
            transcript,
            &apps(),
            &BTreeMap::new(),
            &launcher,
            windows,
            &units,
            &FakeFocuser::default(),
            &FakeArranger::new(Arranged::Done),
            &FakeChooser::default(),
            Ok(None),
        );
        (outcome, launcher.0.into_inner())
    }

    /// Picks the option with the id `pick`, and records the questions.
    #[derive(Default)]
    struct FakeChooser {
        pick: Option<&'static str>,
        questions: RefCell<Vec<String>>,
    }

    impl Chooser for FakeChooser {
        fn choose(&self, question: &str, options: &[&AppEntry]) -> Option<usize> {
            self.questions.borrow_mut().push(question.to_owned());
            options.iter().position(|app| Some(&*app.id) == self.pick)
        }
    }

    /// What `say` did: the outcome, the launched ids, the ids whose windows were
    /// closed, the ids focused and the questions asked.
    struct Said {
        outcome: Outcome,
        launched: Vec<String>,
        closed: Vec<String>,
        focused: Vec<String>,
        arranged: Vec<(String, WindowAction)>,
        questions: Vec<String>,
    }

    #[derive(Default)]
    struct RecordingWindows(RefCell<Vec<String>>);

    impl WindowCloser for RecordingWindows {
        fn close_windows(&self, target: Target) -> Result<u32, CloseError> {
            let (Target::App(id) | Target::Window(id)) = target;
            self.0.borrow_mut().push(id.to_owned());
            Ok(1)
        }
    }

    fn say_choosing(transcript: &str, pick: Option<&'static str>) -> Said {
        say_focusing(transcript, pick, true)
    }

    fn say_focusing(transcript: &str, pick: Option<&'static str>, running: bool) -> Said {
        say_recording(transcript, pick, running, Ok(None))
    }

    fn say_this(transcript: &str, this: Result<Option<ActiveWindow>, CloseError>) -> Said {
        say_recording(transcript, None, true, this)
    }

    fn say_recording(
        transcript: &str,
        pick: Option<&'static str>,
        running: bool,
        this: Result<Option<ActiveWindow>, CloseError>,
    ) -> Said {
        let answer = if running {
            Arranged::Done
        } else {
            Arranged::NotRunning
        };
        let arranger = FakeArranger::new(answer);
        let launcher = FakeLauncher::default();
        let windows = RecordingWindows::default();
        let units = FakeUnits {
            running: 0,
            calls: Cell::new(0),
        };
        let focuser = FakeFocuser {
            running,
            ..FakeFocuser::default()
        };
        let chooser = FakeChooser {
            pick,
            ..FakeChooser::default()
        };
        let outcome = say(
            transcript,
            &apps(),
            &BTreeMap::new(),
            &launcher,
            &windows,
            &units,
            &focuser,
            &arranger,
            &chooser,
            this,
        );
        assert_eq!(units.calls.get(), 0);
        Said {
            outcome,
            launched: launcher.0.into_inner(),
            closed: windows.0.into_inner(),
            focused: focuser.focused.into_inner(),
            arranged: arranger.arranged.into_inner(),
            questions: chooser.questions.into_inner(),
        }
    }

    fn focused(app_id: &str) -> Result<Option<ActiveWindow>, CloseError> {
        Ok(Some(ActiveWindow {
            window: "{1}".into(),
            app_id: app_id.into(),
        }))
    }

    #[test]
    fn say_closes_only_the_focused_window() {
        let said = say_this("close this", focused("org.kde.kcalc"));
        assert_eq!(said.outcome, Outcome::new(OK, "Closing KCalc"));
        assert_eq!(said.closed, ["{1}"]);
        assert!(said.arranged.is_empty());
        assert!(said.questions.is_empty());
    }

    #[test]
    fn say_arranges_the_focused_window() {
        let said = say_this("maximize this window", focused(""));
        assert_eq!(said.outcome, Outcome::new(OK, "Maximizing this window"));
        assert_eq!(said.arranged, [("{1}".to_owned(), WindowAction::Maximize)]);
        assert!(said.closed.is_empty());
    }

    #[test]
    fn say_moves_the_focused_window() {
        let said = say_this("move this to the right", focused(""));
        assert_eq!(
            said.outcome,
            Outcome::new(OK, "Moving this window to the right")
        );
        assert_eq!(said.arranged, [("{1}".to_owned(), WindowAction::TileRight)]);
    }

    #[test]
    fn say_moves_the_picked_app() {
        let said = say_choosing("move fire to desktop two", Some("b.fire"));
        assert_eq!(
            said.outcome,
            Outcome::new(OK, "Moving Firefox to desktop 2")
        );
        assert_eq!(
            said.arranged,
            [("b.fire".to_owned(), WindowAction::MoveToDesktop(2))]
        );
        assert_eq!(said.questions, ["Move which app for \"fire\"?"]);
        assert!(said.launched.is_empty());
    }

    #[test]
    fn say_refuses_this_without_a_window() {
        for transcript in ["close this", "minimize this"] {
            let none = say_this(transcript, Ok(None));
            assert_eq!(none.outcome, Outcome::new(FAILED, "No window to act on"));
            let broken = say_this(transcript, Err(unavailable()));
            assert_eq!(broken.outcome.code, FAILED);
            assert!(broken.outcome.message.contains("focused window"));
            for said in [none, broken] {
                assert!(said.closed.is_empty());
                assert!(said.arranged.is_empty());
            }
        }
    }

    #[test]
    fn a_failed_capture_leaves_named_commands_working() {
        let said = say_this("close kcalc", Err(unavailable()));
        assert_eq!(said.closed, ["org.kde.kcalc"]);
        assert_eq!(said.outcome.code, OK);
    }

    #[test]
    fn a_vanished_window_is_reported_without_sigterm() {
        let units = FakeUnits {
            running: 1,
            calls: Cell::new(0),
        };
        let outcome = say(
            "close this",
            &apps(),
            &BTreeMap::new(),
            &FakeLauncher::default(),
            &FakeWindows(Cell::new(Some(Ok(0)))),
            &units,
            &FakeFocuser::default(),
            &FakeArranger::new(Arranged::Done),
            &FakeChooser::default(),
            focused("org.kde.kcalc"),
        );
        assert_eq!(outcome, Outcome::new(FAILED, "KCalc is no longer open"));
        assert_eq!(units.calls.get(), 0);
    }

    #[test]
    fn typed_arrange_acts_only_on_a_clear_name() {
        let arranger = FakeArranger::new(Arranged::Done);
        let run = |query| {
            arrange(
                query,
                &apps(),
                &BTreeMap::new(),
                WindowAction::Minimize,
                &arranger,
            )
        };
        assert_eq!(run("kcalc"), Outcome::new(OK, "Minimizing KCalc"));
        assert_eq!(run("fire").code, AMBIGUOUS);
        assert_eq!(
            *arranger.arranged.borrow(),
            [("org.kde.kcalc".to_owned(), WindowAction::Minimize)]
        );
    }

    #[test]
    fn say_arranges_the_picked_app() {
        let said = say_choosing("full screen fire", Some("b.fire"));
        assert_eq!(said.outcome, Outcome::new(OK, "Making Firefox full screen"));
        assert_eq!(
            said.arranged,
            [("b.fire".to_owned(), WindowAction::Fullscreen)]
        );
        assert_eq!(said.questions, ["Full screen which app for \"fire\"?"]);
        assert!(said.launched.is_empty());
        assert!(said.focused.is_empty());
    }

    #[test]
    fn arranging_a_stopped_app_launches_and_closes_nothing() {
        let said = say_focusing("minimize kcalc", None, false);
        assert_eq!(said.outcome, Outcome::new(FAILED, "KCalc is not running"));
        assert!(said.launched.is_empty());
        assert!(said.closed.is_empty());
        assert!(said.focused.is_empty());
    }

    #[test]
    fn unsupported_and_broken_arrangers_fail() {
        let apps = apps();
        let unsupported = arrange_app(
            &apps[0],
            WindowAction::Maximize,
            &FakeArranger::new(Arranged::Unsupported),
        );
        assert_eq!(
            unsupported,
            Outcome::new(FAILED, "KCalc can't be maximized")
        );
        let broken = arrange_app(&apps[0], WindowAction::Restore, &BrokenArranger);
        assert_eq!(broken.code, FAILED);
        assert!(broken.message.starts_with("Cannot restore KCalc: "));
    }

    #[test]
    fn placement_messages() {
        let apps = apps();
        let place =
            |action, answer| arrange_app(&apps[0], action, &FakeArranger::new(answer)).message;
        let desktop = WindowAction::MoveToDesktop(9);
        assert_eq!(
            place(WindowAction::TileLeft, Arranged::Done),
            "Moving KCalc to the left"
        );
        assert_eq!(
            place(WindowAction::TileRight, Arranged::Unsupported),
            "KCalc can't be moved"
        );
        assert_eq!(place(desktop, Arranged::Done), "Moving KCalc to desktop 9");
        assert_eq!(
            place(desktop, Arranged::NoSuchDesktop),
            "There is no desktop 9"
        );
        let broken = arrange_app(&apps[0], desktop, &BrokenArranger);
        assert!(broken.message.starts_with("Cannot move KCalc: "));
    }

    #[test]
    fn say_opens_the_picked_app() {
        let said = say_choosing("open fire", Some("b.fire"));
        assert_eq!(said.outcome, Outcome::new(OK, "Opening Firefox"));
        assert_eq!(said.launched, ["b.fire"]);
        assert!(said.closed.is_empty());
        assert_eq!(said.questions, ["Open which app for \"fire\"?"]);
    }

    #[test]
    fn say_closes_the_picked_app() {
        let said = say_choosing("close fire", Some("a.fire"));
        assert_eq!(
            said.outcome,
            Outcome::new(OK, "Closing Firewall (1 window)")
        );
        assert_eq!(said.closed, ["a.fire"]);
        assert!(said.launched.is_empty());
        assert_eq!(said.questions, ["Close which app for \"fire\"?"]);
    }

    #[test]
    fn say_focuses_the_picked_app() {
        let said = say_choosing("switch to fire", Some("b.fire"));
        assert_eq!(said.outcome, Outcome::new(OK, "Switching to Firefox"));
        assert_eq!(said.focused, ["b.fire"]);
        assert!(said.launched.is_empty());
        assert!(said.closed.is_empty());
        assert_eq!(said.questions, ["Switch to which app for \"fire\"?"]);
    }

    #[test]
    fn focusing_a_stopped_app_launches_and_closes_nothing() {
        let said = say_focusing("switch to kcalc", None, false);
        assert_eq!(said.outcome, Outcome::new(FAILED, "KCalc is not running"));
        assert_eq!(said.focused, ["org.kde.kcalc"]);
        assert!(said.launched.is_empty());
        assert!(said.closed.is_empty());
    }

    #[test]
    fn unclear_names_focus_nothing() {
        let focuser = FakeFocuser::default();
        let outcome = focus("fire", &apps(), &BTreeMap::new(), &focuser);
        assert_eq!(outcome.code, AMBIGUOUS);
        let outcome = focus("zzz", &apps(), &BTreeMap::new(), &focuser);
        assert_eq!(outcome.code, NO_MATCH);
        assert!(focuser.focused.borrow().is_empty());
    }

    #[test]
    fn reports_a_failed_focus() {
        let outcome = focus_app(&apps()[0], &BrokenFocuser);
        assert_eq!(outcome.code, FAILED);
        assert_eq!(
            outcome.message,
            format!("Cannot switch to KCalc: {}", unavailable())
        );
    }

    #[test]
    fn say_does_nothing_without_a_pick() {
        for transcript in ["open fire", "close fire", "switch to fire"] {
            let said = say_choosing(transcript, None);
            assert_eq!(said.outcome.code, AMBIGUOUS);
            assert!(said.outcome.message.contains("Firefox (b.fire)"));
            assert!(said.launched.is_empty());
            assert!(said.closed.is_empty());
            assert!(said.focused.is_empty());
        }
    }

    #[test]
    fn say_asks_only_when_ambiguous() {
        for transcript in ["open kcalc", "open zzz", "close zzz", "hello there"] {
            let said = say_choosing(transcript, Some("b.fire"));
            assert!(said.questions.is_empty(), "{transcript:?}");
        }
    }

    #[test]
    fn say_opens_through_the_launcher() {
        let windows = FakeWindows(Cell::new(None));
        let (outcome, launched) = say_with("Could you open KCalc, please?", &windows);
        assert_eq!(outcome, Outcome::new(OK, "Opening KCalc"));
        assert_eq!(launched, ["org.kde.kcalc"]);
    }

    #[test]
    fn say_closes_through_the_window_closer() {
        let windows = FakeWindows(Cell::new(Some(Ok(1))));
        let (outcome, launched) = say_with("Close KCalc.", &windows);
        assert_eq!(outcome, Outcome::new(OK, "Closing KCalc (1 window)"));
        assert!(launched.is_empty());
    }

    #[test]
    fn say_does_nothing_without_a_command() {
        // FakeWindows panics if called.
        let windows = FakeWindows(Cell::new(None));
        let (outcome, launched) = say_with("hello there", &windows);
        assert_eq!(outcome.code, UNRECOGNIZED);
        assert!(launched.is_empty());
    }

    #[test]
    fn utterance_keeps_recorded_speech() {
        for end in [End::Silence, End::MaxLength] {
            assert_eq!(utterance(vec![0.5], end).unwrap(), [0.5]);
        }
    }

    #[test]
    fn utterance_reports_no_speech() {
        let outcome = utterance(vec![0.0], End::NoSpeech).unwrap_err();
        assert_eq!(outcome, Outcome::new(UNRECOGNIZED, "Didn't hear anything"));
    }

    struct FakeTranscriber(Result<&'static str, &'static str>);

    impl Transcriber for FakeTranscriber {
        fn transcribe(&self, _: &[f32], _: &str) -> Result<String, SttError> {
            self.0
                .map(str::to_owned)
                .map_err(|reason| SttError::Transcribe(reason.into()))
        }
    }

    fn hear_with(result: Result<&'static str, &'static str>) -> Result<String, Outcome> {
        hear(&[], &FakeTranscriber(result), "")
    }

    /// Answers with the prompt it was given.
    struct EchoTranscriber;

    impl Transcriber for EchoTranscriber {
        fn transcribe(&self, _: &[f32], prompt: &str) -> Result<String, SttError> {
            Ok(prompt.to_owned())
        }
    }

    #[test]
    fn hear_passes_the_prompt_on_unchanged() {
        let prompt = "System Settings, Dolphin";
        assert_eq!(hear(&[], &EchoTranscriber, prompt).unwrap(), prompt);
    }

    #[test]
    fn hear_returns_the_spoken_words() {
        assert_eq!(hear_with(Ok(" Open KCalc. ")).unwrap(), "Open KCalc.");
        let tagged = hear_with(Ok("[MUSIC] Open (coughs) KCalc.")).unwrap();
        assert_eq!(tagged, "Open KCalc.");
    }

    #[test]
    fn hear_reports_silence() {
        for text in ["", "[BLANK_AUDIO]", " (music) "] {
            let outcome = hear_with(Ok(text)).unwrap_err();
            assert_eq!(outcome, Outcome::new(UNRECOGNIZED, "Didn't hear anything"));
        }
    }

    #[test]
    fn hear_reports_transcriber_errors() {
        let outcome = hear_with(Err("boom")).unwrap_err();
        assert_eq!(outcome, Outcome::new(FAILED, "transcription failed: boom"));
    }

    #[test]
    fn list_is_sorted_by_name() {
        assert_eq!(
            list(&apps()),
            "b.fire\tFirefox\na.fire\tFirewall\norg.kde.kcalc\tKCalc\n"
        );
    }
}
