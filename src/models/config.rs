use serde::Deserialize;
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct ConfigError {
    pub message: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub owners: HashMap<String, OwnerConfig>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerConfig {
    #[serde(default, alias = "repo")]
    pub repos: Vec<String>,
    #[serde(default, alias = "reviewer")]
    pub reviewers: Vec<String>,
}

impl Config {
    /// Loads the configuration from `explicit` when given, otherwise from the
    /// default location. A missing default file is not an error.
    pub fn load_from(explicit: Option<&Path>) -> Result<Config, ConfigError> {
        match explicit {
            Some(path) => Config::read(path),
            None => match Config::default_path() {
                Some(path) => Config::read_if_exists(&path),
                None => Ok(Config::default()),
            },
        }
    }

    pub fn default_path() -> Option<PathBuf> {
        dirs::home_dir().map(|home| home.join(".relgen.toml"))
    }

    /// Returns the repositories and reviewers configured for `owner`, matching
    /// the owner name case-insensitively, or empty lists when there is no
    /// section for it.
    pub fn for_owner(&self, owner: &str) -> OwnerConfig {
        let key = self
            .owners
            .keys()
            .find(|name| name.eq_ignore_ascii_case(owner));

        match key {
            Some(key) => OwnerConfig {
                repos: self.owners[key].repos.clone(),
                reviewers: self.owners[key].reviewers.clone(),
            },
            None => OwnerConfig::default(),
        }
    }

    fn read_if_exists(path: &Path) -> Result<Config, ConfigError> {
        if path.exists() {
            Config::read(path)
        } else {
            Ok(Config::default())
        }
    }

    fn read(path: &Path) -> Result<Config, ConfigError> {
        let contents = fs::read_to_string(path).map_err(|err| ConfigError {
            message: format!("Failed to read config file {}: {err}", path.display()),
        })?;

        toml::from_str(&contents).map_err(|err| ConfigError {
            message: format!("Failed to parse config file {}: {err}", path.display()),
        })
    }
}
