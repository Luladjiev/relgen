use crate::models::config::Config;
use clap::Parser;
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(version)]
pub struct Args {
    #[arg(long, help = "Base branch to use for the Pull Request")]
    pub base: String,
    #[arg(
        long,
        help = "Prettified name of the base branch to use for the title of the Pull Request"
    )]
    pub base_name: Option<String>,
    #[arg(long, help = "Head branch to use for the Pull Request")]
    pub head: String,
    #[arg(long, help = "Repositories owner")]
    pub owner: String,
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
}

impl Args {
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
            return Err(format!(
                "No repositories specified for owner `{}`: pass --repo or add `[owners.{}]` to the config file",
                self.owner, self.owner
            ));
        }

        Ok(())
    }
}

fn dedup(values: &mut Vec<String>) {
    let mut seen = HashSet::new();
    values.retain(|value| seen.insert(value.clone()));
}
