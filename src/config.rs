//! User configuration, `~/.config/summon/config.toml`.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Spoken name to desktop id.
    pub aliases: BTreeMap<String, String>,
    /// Whisper model file, instead of [`default_model_path`].
    pub model: Option<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("invalid config {path}: {source}")]
    Parse {
        path: PathBuf,
        source: Box<toml::de::Error>,
    },
}

/// `$XDG_CONFIG_HOME/summon/config.toml`, or under `~/.config`.
pub fn default_path() -> Option<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(".config")))?;
    Some(base.join("summon/config.toml"))
}

/// `$XDG_DATA_HOME/summon/ggml-base.en.bin`, or under `~/.local/share`.
pub fn default_model_path() -> Option<PathBuf> {
    let base = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(".local/share")))?;
    Some(base.join("summon/ggml-base.en.bin"))
}

/// A missing file means the default configuration.
pub fn load(path: &Path) -> Result<Config, ConfigError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Config::default()),
        Err(source) => {
            return Err(ConfigError::Read {
                path: path.to_owned(),
                source,
            });
        }
    };
    toml::from_str(&text).map_err(|source| ConfigError::Parse {
        path: path.to_owned(),
        source: Box::new(source),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/config")
            .join(name)
    }

    #[test]
    fn reads_aliases() {
        let config = load(&fixture("aliases.toml")).unwrap();
        assert_eq!(config.aliases["browser"], "org.mozilla.firefox");
    }

    #[test]
    fn reads_model_path() {
        let config = load(&fixture("model.toml")).unwrap();
        assert_eq!(config.model, Some("/opt/models/ggml-small.en.bin".into()));
    }

    #[test]
    fn missing_file_is_default() {
        assert_eq!(load(&fixture("absent.toml")).unwrap(), Config::default());
    }

    #[test]
    fn unknown_keys_are_rejected() {
        let error = load(&fixture("typo.toml")).unwrap_err();
        assert!(matches!(error, ConfigError::Parse { .. }));
    }
}
