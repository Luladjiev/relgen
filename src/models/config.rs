use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub owners: BTreeMap<String, OwnerConfig>,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerConfig {
    #[serde(default, alias = "repo", skip_serializing_if = "Vec::is_empty")]
    pub repos: Vec<String>,
    #[serde(default, alias = "reviewer", skip_serializing_if = "Vec::is_empty")]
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

    /// The config file a command works with: `explicit` when given, otherwise
    /// the default location. Fails only when `explicit` is missing and the
    /// home directory cannot be resolved.
    pub fn resolve_path(explicit: Option<&Path>) -> Result<PathBuf, ConfigError> {
        match explicit {
            Some(path) => Ok(path.to_path_buf()),
            None => Config::default_path().ok_or_else(|| ConfigError {
                message: "Could not resolve the home directory".to_string(),
            }),
        }
    }

    /// Like [`Config::load_from`] but a missing file is treated as an empty
    /// configuration.
    pub fn load_or_default(path: &Path) -> Result<Config, ConfigError> {
        Config::read_if_exists(path)
    }

    /// Replaces the section of `owner`, keeping the other owners untouched.
    /// An existing section with a differently cased name is replaced as well.
    pub fn set_owner(&mut self, owner: &str, repos: Vec<String>, reviewers: Vec<String>) {
        let existing = self
            .owners
            .keys()
            .find(|name| name.eq_ignore_ascii_case(owner))
            .cloned();

        if let Some(existing) = existing {
            self.owners.remove(&existing);
        }

        self.owners
            .insert(owner.to_string(), OwnerConfig { repos, reviewers });
    }

    pub fn save_at(&self, path: &Path) -> Result<(), ConfigError> {
        let contents = toml::to_string_pretty(self).map_err(|err| ConfigError {
            message: format!("Failed to encode the config: {err}"),
        })?;

        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| ConfigError {
                    message: format!("Failed to create the directory {}: {err}", parent.display()),
                })?;
            }
        }

        // Write next to the target and rename over it, so a crash mid-write
        // cannot truncate the other owners' sections.
        let temp = path.with_extension("tmp");

        fs::write(&temp, contents).map_err(|err| ConfigError {
            message: format!("Failed to write config file {}: {err}", temp.display()),
        })?;

        fs::rename(&temp, path).map_err(|err| {
            let _ = fs::remove_file(&temp);
            ConfigError {
                message: format!("Failed to write config file {}: {err}", path.display()),
            }
        })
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

    /// The file as it is on disk, comments and formatting included.
    pub fn read_source(path: &Path) -> Result<String, ConfigError> {
        fs::read_to_string(path).map_err(|err| ConfigError {
            message: format!("Failed to read config file {}: {err}", path.display()),
        })
    }

    /// Parses contents read from `path`, naming the file in the error so a
    /// malformed config is easy to find.
    pub fn parse(contents: &str, path: &Path) -> Result<Config, ConfigError> {
        toml::from_str(contents).map_err(|err| ConfigError {
            message: format!("Failed to parse config file {}: {err}", path.display()),
        })
    }

    fn read(path: &Path) -> Result<Config, ConfigError> {
        Config::parse(&Config::read_source(path)?, path)
    }
}
