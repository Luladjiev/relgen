use crate::models::config::Config;
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(version, args_conflicts_with_subcommands = true)]
pub struct Args {
    #[arg(long, help = "Base branch to use for the Pull Request")]
    pub base: Option<String>,
    #[arg(
        long,
        help = "Prettified name of the base branch to use for the title of the Pull Request"
    )]
    pub base_name: Option<String>,
    #[arg(long, help = "Head branch to use for the Pull Request")]
    pub head: Option<String>,
    #[arg(long, help = "Repositories owner")]
    pub owner: Option<String>,
    #[arg(
        long,
        help = "List of repositories to create Pull Requests to, overriding the config file"
    )]
    pub repo: Vec<String>,
    #[arg(
        long,
        help = "List of reviewers to add to each Pull Request, overriding the config file"
    )]
    pub reviewer: Vec<String>,
    #[arg(
        long,
        value_name = "PATH",
        help = "Config file with default repositories and reviewers per owner [default: ~/.relgen.toml]"
    )]
    pub config: Option<PathBuf>,
    #[arg(long, help = "Dry run mode, no Pull Requests will be created")]
    pub dry_run: bool,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(clap::Subcommand, Debug)]
pub enum Command {
    /// Manage the repositories and reviewers config file
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
}

#[derive(clap::Subcommand, Debug)]
pub enum ConfigAction {
    /// Interactively choose the repositories and reviewers of an owner
    Set(ConfigSetArgs),
    /// Print the config file
    Show(ConfigShowArgs),
}

#[derive(clap::Args, Debug)]
pub struct ConfigSetArgs {
    #[arg(long, help = "Repositories owner")]
    pub owner: String,
    #[arg(
        long,
        value_name = "PATH",
        help = "Config file to write [default: ~/.relgen.toml]"
    )]
    pub config: Option<PathBuf>,
}

#[derive(clap::Args, Debug)]
pub struct ConfigShowArgs {
    #[arg(
        long,
        value_name = "PATH",
        help = "Config file to print [default: ~/.relgen.toml]"
    )]
    pub config: Option<PathBuf>,
}

/// A complete set of arguments for a release run.
#[derive(Debug)]
pub struct Release {
    pub base: String,
    pub base_name: Option<String>,
    pub head: String,
    pub owner: String,
    pub repo: Vec<String>,
    pub reviewer: Vec<String>,
    pub dry_run: bool,
    pub config: Option<PathBuf>,
}

impl Args {
    /// Collects the arguments needed to create Pull Requests, failing when the
    /// release flags are incomplete (they are not required when a subcommand
    /// such as `config set` is used).
    pub fn release(&self) -> Result<Release, String> {
        let (Some(base), Some(head), Some(owner)) = (&self.base, &self.head, &self.owner) else {
            let mut missing = Vec::new();

            if self.base.is_none() {
                missing.push("--base");
            }
            if self.head.is_none() {
                missing.push("--head");
            }
            if self.owner.is_none() {
                missing.push("--owner");
            }

            return Err(format!(
                "Missing required argument(s): {}",
                missing.join(", ")
            ));
        };

        Ok(Release {
            base: base.clone(),
            base_name: self.base_name.clone(),
            head: head.clone(),
            owner: owner.clone(),
            repo: self.repo.clone(),
            reviewer: self.reviewer.clone(),
            dry_run: self.dry_run,
            config: self.config.clone(),
        })
    }
}

impl Release {
    /// Fills repositories and reviewers from the config section of the given
    /// owner when they were not passed on the command line.
    pub fn apply_config(&mut self, config: Config) {
        let owner = config.for_owner(&self.owner);

        if self.repo.is_empty() {
            self.repo = owner.repos;
        }

        if self.reviewer.is_empty() {
            self.reviewer = owner.reviewers;
        }

        dedup(&mut self.repo);
        dedup(&mut self.reviewer);
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.repo.is_empty() {
            let path = self
                .config
                .clone()
                .or_else(Config::default_path)
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "the config file".to_string());

            return Err(format!(
                "No repositories specified for owner `{}`: pass --repo or add `[owners.{}]` to {path}",
                self.owner, self.owner
            ));
        }

        Ok(())
    }
}

fn dedup(values: &mut Vec<String>) {
    let mut kept: Vec<String> = Vec::new();
    values.retain(|value| {
        if kept.iter().any(|seen| seen.eq_ignore_ascii_case(value)) {
            false
        } else {
            kept.push(value.clone());
            true
        }
    });
}
