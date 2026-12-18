use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Context;
use clap::{Parser, Subcommand};
use summon::audio::MicSource;
use summon::closer::kwin::KwinCloser;
use summon::closer::units::SystemdKiller;
use summon::config::{self, Config};
use summon::index::AppEntry;
use summon::launcher::KstartLauncher;
use summon::notify::{DesktopNotifier, Notifier};
use summon::stt::{self, WhisperTranscriber};
use summon::vad::VadConfig;
use summon::{audio, cli, index};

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
    /// List the apps summon knows about
    List,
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
    let apps = index::scan(&index::default_dirs());
    let outcome = match command {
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
        Command::Say { text } => say(&text.join(" "), &apps, &load_config()?),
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
            match cli::hear(&samples, &transcriber) {
                Ok(text) => {
                    writeln!(io::stdout(), "{text}")?;
                    if dry_run {
                        return Ok(cli::OK);
                    }
                    say(&text, &apps, &config)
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
            let mut mic = MicSource::open_default()?;
            eprintln!("Listening…");
            let (samples, end) = audio::record(&mut mic, VadConfig::default())?;
            drop(mic);
            // Saved first, so a failed transcription still leaves the sample.
            if let Some(path) = save {
                stt::write_wav(&path, &samples)?;
            }
            match cli::utterance(samples, end).and_then(|samples| cli::hear(&samples, &transcriber))
            {
                Ok(text) => {
                    writeln!(io::stdout(), "{text}")?;
                    if dry_run {
                        return Ok(cli::OK);
                    }
                    say(&text, &apps, &config)
                }
                Err(outcome) => outcome,
            }
        }
    };
    report(&outcome.message);
    Ok(outcome.code)
}

fn say(transcript: &str, apps: &[AppEntry], config: &Config) -> cli::Outcome {
    cli::say(
        transcript,
        apps,
        &config.aliases,
        &KstartLauncher::default(),
        &KwinCloser,
        &SystemdKiller,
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
