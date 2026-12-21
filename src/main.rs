use std::convert::Infallible;
use std::io::{self, Write};
use std::os::unix::net::UnixListener;
use std::panic::resume_unwind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Instant;

use anyhow::Context;
use clap::{Parser, Subcommand};
use notify_rust::{Hint, Notification, Timeout};
use summon::active::{self, ActiveWindow};
use summon::arranger::{KwinArranger, WindowAction};
use summon::audio::MicSource;
use summon::chooser::NotificationChooser;
use summon::closer::CloseError;
use summon::closer::kwin::KwinCloser;
use summon::closer::units::SystemdKiller;
use summon::command;
use summon::config::{self, Config};
use summon::focuser::KwinFocuser;
use summon::index::AppEntry;
use summon::launcher::KstartLauncher;
use summon::media::MprisPlayer;
use summon::notify::{DesktopNotifier, Notifier};
use summon::stt::{self, Transcriber, WhisperTranscriber};
use summon::vad::VadConfig;
use summon::volume::WpctlVolume;
use summon::watcher::KwinWatcher;
use summon::{audio, cli, eval, index, ipc, prompt};

/// Offline launcher for KDE Plasma.
#[derive(Parser)]
#[command(version)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Open an app
    Open {
        #[arg(required = true)]
        app: Vec<String>,
    },
    /// Close an app's windows
    Close {
        #[arg(required = true)]
        app: Vec<String>,
    },
    /// Switch to an app's window
    Focus {
        #[arg(required = true)]
        app: Vec<String>,
    },
    /// Minimize an app's windows
    Minimize {
        #[arg(required = true)]
        app: Vec<String>,
    },
    /// Maximize an app's window
    Maximize {
        #[arg(required = true)]
        app: Vec<String>,
    },
    /// Make an app's window full screen
    Fullscreen {
        #[arg(required = true)]
        app: Vec<String>,
    },
    /// Undo minimize, maximize and full screen
    Restore {
        #[arg(required = true)]
        app: Vec<String>,
    },
    /// Move an app's window to half of the screen or to another desktop
    Move {
        #[arg(required = true)]
        app: Vec<String>,
        /// "left", "right" or a desktop number
        #[arg(long, value_parser = place)]
        to: WindowAction,
    },
    /// Run a spoken-style command, such as "could you open Firefox?"
    Say {
        #[arg(required = true)]
        text: Vec<String>,
    },
    /// Run the command spoken in a 16 kHz WAV file
    Transcribe {
        wav: PathBuf,
        /// Whisper model file
        #[arg(long)]
        model: Option<PathBuf>,
        /// Only print what was heard
        #[arg(long)]
        dry_run: bool,
    },
    /// Run the command spoken into the default microphone
    Listen {
        /// Whisper model file
        #[arg(long)]
        model: Option<PathBuf>,
        /// Only print what was heard
        #[arg(long)]
        dry_run: bool,
        /// Also write the recording to a WAV file
        #[arg(long)]
        save: Option<PathBuf>,
    },
    /// Score speech accuracy on labelled recordings, without acting
    Eval {
        /// Folder with WAV files and an expected.toml that labels them
        dir: PathBuf,
        /// Whisper model file
        #[arg(long)]
        model: Option<PathBuf>,
        /// Transcribe without the app-name prompt
        #[arg(long)]
        no_prompt: bool,
    },
    /// List the apps summon knows about
    List,
    /// Keep the model loaded and listen on every trigger
    Daemon {
        /// Whisper model file
        #[arg(long)]
        model: Option<PathBuf>,
    },
    /// Ask the running daemon to listen for one command
    Trigger,
}

fn main() -> ExitCode {
    match run(Args::parse().command) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            report(&format!("{error:#}"));
            ExitCode::from(cli::FAILED)
        }
    }
}

fn run(command: Command) -> anyhow::Result<u8> {
    // Neither of these needs the app scan: the daemon scans on every trigger.
    match command {
        Command::Daemon { model } => return daemon(model),
        Command::Trigger => {
            ipc::send_trigger(&socket_path()?)?;
            return Ok(cli::OK);
        }
        _ => {}
    }
    let apps = index::scan(&index::default_dirs());
    let outcome = match command {
        Command::Daemon { .. } | Command::Trigger => unreachable!("handled above"),
        Command::Eval {
            dir,
            model,
            no_prompt,
        } => return evaluate(&dir, model, no_prompt, &apps),
        Command::List => {
            return match io::stdout().write_all(cli::list(&apps).as_bytes()) {
                // `summon list | head` closes the pipe early.
                Err(error) if error.kind() != io::ErrorKind::BrokenPipe => Err(error.into()),
                _ => Ok(cli::OK),
            };
        }
        Command::Open { app } => cli::open(
            &app.join(" "),
            &apps,
            &load_config()?.aliases,
            &KstartLauncher::default(),
        ),
        Command::Close { app } => cli::close(
            &app.join(" "),
            &apps,
            &load_config()?.aliases,
            &KwinCloser,
            &SystemdKiller,
        ),
        Command::Focus { app } => {
            cli::focus(&app.join(" "), &apps, &load_config()?.aliases, &KwinFocuser)
        }
        Command::Minimize { app } => arrange(&app, &apps, WindowAction::Minimize)?,
        Command::Maximize { app } => arrange(&app, &apps, WindowAction::Maximize)?,
        Command::Fullscreen { app } => arrange(&app, &apps, WindowAction::Fullscreen)?,
        Command::Restore { app } => arrange(&app, &apps, WindowAction::Restore)?,
        Command::Move { app, to } => arrange(&app, &apps, to)?,
        Command::Say { text } => {
            let config = load_config()?;
            say(&text.join(" "), &apps, &config, active::capture())
        }
        Command::Transcribe {
            wav,
            model,
            dry_run,
        } => {
            let config = load_config()?;
            let model = resolve_model(model, &config)?;
            // A bad recording fails before the slow model load.
            let samples = stt::read_wav(&wav)?;
            let transcriber = WhisperTranscriber::load(&model)?;
            let prompt = prompt::vocabulary(&apps, &config.aliases);
            match cli::hear(&samples, &transcriber, &prompt) {
                Ok(text) => {
                    writeln!(io::stdout(), "{text}")?;
                    if dry_run {
                        return Ok(cli::OK);
                    }
                    say(&text, &apps, &config, active::capture())
                }
                Err(outcome) => outcome,
            }
        }
        Command::Listen {
            model,
            dry_run,
            save,
        } => {
            let config = load_config()?;
            // Loaded before the mic opens, so nobody talks during the model load.
            let transcriber = WhisperTranscriber::load(&resolve_model(model, &config)?)?;
            let cue = || eprintln!("Listening…");
            let mut never = || false;
            match listen_once(
                &transcriber,
                &apps,
                &config,
                dry_run,
                save.as_deref(),
                cue,
                &mut never,
            )? {
                Some(outcome) => outcome,
                None => return Ok(cli::OK),
            }
        }
    };
    report(&outcome.message);
    Ok(outcome.code)
}

/// Transcribes each labelled recording in `dir` and prints how it scored.
fn evaluate(
    dir: &Path,
    model: Option<PathBuf>,
    no_prompt: bool,
    apps: &[AppEntry],
) -> anyhow::Result<u8> {
    let config = load_config()?;
    let model = resolve_model(model, &config)?;
    let labels = dir.join("expected.toml");
    let toml = std::fs::read_to_string(&labels)
        .with_context(|| format!("cannot read {}", labels.display()))?;
    // Bad labels and recordings fail before the slow model load.
    let recordings = eval::parse_cases(&toml, apps, &config.aliases)?
        .into_iter()
        .map(|case| {
            let samples = stt::read_wav(&dir.join(&case.file))
                .with_context(|| format!("cannot read {}", case.file))?;
            Ok((case, samples))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    let transcriber = WhisperTranscriber::load(&model)?;
    let prompt = if no_prompt {
        String::new()
    } else {
        prompt::vocabulary(apps, &config.aliases)
    };

    let mut all = Vec::with_capacity(recordings.len());
    for (case, samples) in recordings {
        let start = Instant::now();
        let heard = cli::hear(&samples, &transcriber, &prompt);
        let took = start.elapsed();
        let heard = match heard {
            Ok(text) => text,
            Err(outcome) if outcome.code == cli::UNRECOGNIZED => String::new(),
            Err(outcome) => anyhow::bail!("{}: {}", case.file, outcome.message),
        };
        let verdict = eval::judge(&heard, &case.expected, apps, &config.aliases);
        let scored = eval::Scored {
            file: case.file,
            heard,
            verdict,
            took,
        };
        writeln!(io::stdout(), "{}", eval::line(&scored))?;
        all.push(scored);
    }
    writeln!(io::stdout(), "{}", eval::summary(&all))?;
    let passed = all.iter().all(|scored| scored.verdict == eval::Verdict::Ok);
    Ok(if passed { cli::OK } else { cli::FAILED })
}

/// Runs one command per trigger until the process is stopped.
fn daemon(model: Option<PathBuf>) -> anyhow::Result<u8> {
    let config = load_config()?;
    // Loaded before binding, so a trigger is only accepted once it can be served.
    let transcriber = WhisperTranscriber::load(&resolve_model(model, &config)?)?;
    let listener = ipc::bind(&socket_path()?)?;
    let Err(error) = serve(&listener, &transcriber);
    report(&format!("socket error, stopping: {error}"));
    Ok(cli::SOCKET_LOST)
}

/// The daemon's loop. Only a socket error ends it.
fn serve(listener: &UnixListener, transcriber: &dyn Transcriber) -> io::Result<Infallible> {
    loop {
        ipc::wait_for_trigger(listener)?;
        // Re-read every time, so new apps and aliases work without a restart.
        let apps = index::scan(&index::default_dirs());
        let mut stop = || {
            ipc::poll_trigger(listener).unwrap_or_else(|error| {
                eprintln!("cannot poll the socket: {error}");
                false
            })
        };
        let result = load_config().and_then(|config| {
            listen_once(
                transcriber,
                &apps,
                &config,
                false,
                None,
                listening_cue,
                &mut stop,
            )
        });
        match result {
            Ok(Some(outcome)) => report(&outcome.message),
            Ok(None) => {}
            Err(error) => report(&format!("{error:#}")),
        }
        // Triggers sent while busy are dropped, not replayed.
        ipc::discard_pending(listener)?;
    }
}

fn socket_path() -> anyhow::Result<PathBuf> {
    ipc::socket_path().context("XDG_RUNTIME_DIR is not set")
}

/// Tells the user the mic is open. Not a [`Notifier`] message: it must not linger.
fn listening_cue() {
    eprintln!("Listening…");
    let shown = Notification::new()
        .appname("summon")
        .summary("summon")
        .body("Listening… press again to stop")
        .hint(Hint::Transient(true))
        // The VAD cap on a recording.
        .timeout(Timeout::Milliseconds(6000))
        .show();
    if let Err(error) = shown {
        eprintln!("cannot show a notification: {error}");
    }
}

/// Records one command from the microphone and runs it. `None` after a dry run.
/// `cue` runs once the mic is open; recording ends early when `stop` returns true.
fn listen_once(
    transcriber: &dyn Transcriber,
    apps: &[AppEntry],
    config: &Config,
    dry_run: bool,
    save: Option<&Path>,
    cue: impl FnOnce(),
    stop: &mut dyn FnMut() -> bool,
) -> anyhow::Result<Option<cli::Outcome>> {
    // Now, as focus can move while the user talks. On a thread, so the mic isn't delayed.
    let capture = thread::spawn(active::capture);
    let mut mic = MicSource::open_default()?;
    cue();
    let (samples, end) = audio::record_until(&mut mic, VadConfig::default(), stop)?;
    drop(mic);
    // Saved first, so a failed transcription still leaves the sample.
    if let Some(path) = save {
        stt::write_wav(path, &samples)?;
    }
    let prompt = prompt::vocabulary(apps, &config.aliases);
    let heard =
        cli::utterance(samples, end).and_then(|samples| cli::hear(&samples, transcriber, &prompt));
    let outcome = match heard {
        Ok(text) => {
            writeln!(io::stdout(), "{text}")?;
            if dry_run {
                return Ok(None);
            }
            let this = capture.join().unwrap_or_else(|panic| resume_unwind(panic));
            say(&text, apps, config, this)
        }
        Err(outcome) => outcome,
    };
    Ok(Some(outcome))
}

fn place(text: &str) -> Result<WindowAction, &'static str> {
    command::destination(text).ok_or(r#"expected "left", "right" or a desktop number"#)
}

fn arrange(
    app: &[String],
    apps: &[AppEntry],
    action: WindowAction,
) -> anyhow::Result<cli::Outcome> {
    Ok(cli::arrange(
        &app.join(" "),
        apps,
        &load_config()?.aliases,
        action,
        &KwinArranger,
    ))
}

fn say(
    transcript: &str,
    apps: &[AppEntry],
    config: &Config,
    this: Result<Option<ActiveWindow>, CloseError>,
) -> cli::Outcome {
    cli::say(
        transcript,
        apps,
        &config.aliases,
        &cli::Tools {
            launcher: &KstartLauncher::default(),
            windows: &KwinCloser,
            units: &SystemdKiller,
            focuser: &KwinFocuser,
            arranger: &KwinArranger,
            chooser: &NotificationChooser,
            watcher: &KwinWatcher,
            media: &MprisPlayer,
            volume: &WpctlVolume::default(),
        },
        this,
    )
}

fn resolve_model(arg: Option<PathBuf>, config: &Config) -> anyhow::Result<PathBuf> {
    arg.or_else(|| config.model.clone())
        .or_else(config::default_model_path)
        .context("no home directory")
}

fn load_config() -> anyhow::Result<Config> {
    let path = config::default_path().context("no home directory")?;
    Ok(config::load(&path)?)
}

fn report(message: &str) {
    eprintln!("{message}");
    DesktopNotifier.notify(message);
}
