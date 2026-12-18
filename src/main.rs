use std::io::{self, Write};
use std::process::ExitCode;

use anyhow::Context;
use clap::{Parser, Subcommand};
use summon::closer::kwin::KwinCloser;
use summon::closer::units::SystemdKiller;
use summon::config::{self, Config};
use summon::launcher::KstartLauncher;
use summon::notify::{DesktopNotifier, Notifier};
use summon::{cli, index};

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
        Command::Say { text } => cli::say(
            &text.join(" "),
            &apps,
            &load_config()?.aliases,
            &KstartLauncher::default(),
            &KwinCloser,
            &SystemdKiller,
        ),
    };
    report(&outcome.message);
    Ok(outcome.code)
}

fn load_config() -> anyhow::Result<Config> {
    let path = config::default_path().context("no home directory")?;
    Ok(config::load(&path)?)
}

fn report(message: &str) {
    eprintln!("{message}");
    DesktopNotifier.notify(message);
}
