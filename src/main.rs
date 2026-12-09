mod config_editor;
mod config_view;
mod github;
mod models;

use crate::github::octocrab::OctocrabClient;
use clap::Parser;
use futures::future::join_all;
use github::service::GitHub;
use models::args::{Args, Command, ConfigAction};
use models::config::Config;
use octocrab::Octocrab;

#[tokio::main]
async fn main() {
    let args = match Args::try_parse() {
        Ok(args) => args,
        Err(e) => {
            e.exit();
        }
    };

    match &args.command {
        Some(Command::Config {
            action: ConfigAction::Set(set),
        }) => {
            let gh = github_client();

            if let Err(message) =
                config_editor::set_for_owner(&gh, &set.owner, set.config.as_deref()).await
            {
                eprintln!("{message}");
                std::process::exit(1);
            }

            return;
        }
        Some(Command::Config {
            action: ConfigAction::Show(show),
        }) => {
            match config_view::render(show.config.as_deref()) {
                Ok(rendered) => {
                    if let Err(message) = write_stdout(&rendered) {
                        eprintln!("{message}");
                        std::process::exit(1);
                    }
                }
                Err(message) => {
                    eprintln!("{message}");
                    std::process::exit(1);
                }
            }

            return;
        }
        None => {}
    }

    let mut release = match args.release() {
        Ok(release) => release,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(1);
        }
    };

    let config = match Config::load_from(args.config.as_deref()) {
        Ok(config) => config,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    };
    release.apply_config(config);

    if let Err(message) = release.validate() {
        eprintln!("{message}");
        std::process::exit(1);
    }

    let gh = github_client();

    let repos = gh
        .get_repos_with_changes(&release.owner, &release.repo, &release.base, &release.head)
        .await;

    let (gh, release) = (&gh, &release);

    let created = join_all(repos.iter().map(|repo| async move {
        gh.create_pr(
            &release.owner,
            repo,
            &release.base,
            &release.base_name,
            &release.head,
            release.dry_run,
        )
        .await
        .map(|pr_number| pr_number.map(|n| (repo, n)))
    }))
    .await;

    let prs = created
        .into_iter()
        .filter_map(|res| res.inspect_err(|err| eprintln!("{err}")).ok().flatten());

    let reviewed = join_all(prs.map(|(repo, pr_number)| {
        gh.request_reviews(
            &release.owner,
            repo,
            pr_number,
            &release.reviewer,
            release.dry_run,
        )
    }))
    .await;

    for err in reviewed.into_iter().filter_map(Result::err) {
        eprintln!("{err}");
    }
}

/// Prints `text` to stdout. `relgen config show | head` closes the pipe before
/// everything is written, and `print!` panics on that EPIPE, so a broken pipe
/// just ends the output.
fn write_stdout(text: &str) -> Result<(), String> {
    use std::io::Write;

    let mut stdout = std::io::stdout().lock();

    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        Err(err) => Err(format!("Failed to write to stdout: {err}")),
    }
}

/// Reads `GITHUB_TOKEN` and builds the GitHub client. Only the paths that talk
/// to GitHub call this, so argument and config errors surface first.
fn github_client() -> GitHub<OctocrabClient> {
    let token = match std::env::var("GITHUB_TOKEN") {
        Ok(token) => token,
        Err(e) => {
            eprintln!("Failed to retrieve GITHUB_TOKEN: {e}");
            std::process::exit(1);
        }
    };

    let octocrab = Octocrab::builder()
        .personal_token(token)
        .build()
        .expect("Failed to instantiate Octocrab");

    GitHub {
        client: OctocrabClient { octocrab },
    }
}
