use crate::github::client::GithubClient;
use crate::github::service::GitHub;
use crate::models::config::Config;
use inquire::list_option::ListOption;
use inquire::validator::{ErrorMessage, Validation};
use inquire::{InquireError, MultiSelect, Text};
use std::io::IsTerminal;
use std::path::Path;

const TTY_REQUIRED: &str = "`relgen config set` needs an interactive terminal";
const PROMPT_HINT: &str = "Type to filter, space toggles, → selects the filtered entries, ← clears";

/// Interactively fills the section of `owner` in the config file with the
/// repositories and reviewers picked from GitHub.
pub async fn set_for_owner<C: GithubClient>(
    gh: &GitHub<C>,
    owner: &str,
    explicit_config: Option<&Path>,
) -> Result<(), String> {
    // Checked before any network call: without a terminal the prompt cannot
    // open anyway.
    if !std::io::stdin().is_terminal() {
        return Err(TTY_REQUIRED.to_string());
    }

    choose_and_save(gh, owner, explicit_config).await
}

async fn choose_and_save<C: GithubClient>(
    gh: &GitHub<C>,
    owner: &str,
    explicit_config: Option<&Path>,
) -> Result<(), String> {
    let path = match explicit_config {
        Some(path) => path.to_path_buf(),
        None => Config::default_path().ok_or("Could not resolve the home directory")?,
    };

    let mut config = Config::load_or_default(&path).map_err(|err| err.to_string())?;
    let current = config.for_owner(owner);

    let repos = gh.client.repos(owner).await.map_err(|err| err.message)?;

    if repos.is_empty() {
        return Err(format!("No repositories found for `{owner}`"));
    }

    let repo_options = merge_with_existing(repos, &current.repos);
    let repo_defaults = indices_of(&repo_options, &current.repos);

    let repos = MultiSelect::new(
        &format!("Repositories of `{owner}` to release"),
        repo_options,
    )
    .with_default(&repo_defaults)
    .with_page_size(15)
    .with_help_message(PROMPT_HINT)
    .with_validator(|chosen: &[ListOption<&String>]| {
        if chosen.is_empty() {
            Ok(Validation::Invalid(ErrorMessage::from(
                "Select at least one repository",
            )))
        } else {
            Ok(Validation::Valid)
        }
    })
    .prompt()
    .map_err(describe)?;

    let reviewers = choose_reviewers(gh, owner, &current.reviewers).await?;

    config.set_owner(owner, repos.clone(), reviewers.clone());
    config.save_at(&path).map_err(|err| err.to_string())?;

    println!(
        "Saved {} repositories and {} reviewers for `{owner}` to {}",
        repos.len(),
        reviewers.len(),
        path.display()
    );

    Ok(())
}

async fn choose_reviewers<C: GithubClient>(
    gh: &GitHub<C>,
    owner: &str,
    current: &[String],
) -> Result<Vec<String>, String> {
    let members = match gh.client.members(owner).await {
        Ok(members) => members,
        Err(err) => {
            eprintln!("Could not list the members of `{owner}` ({err}), enter reviewers manually.");
            Vec::new()
        }
    };

    if members.is_empty() {
        let default = current.join(", ");
        let answer = Text::new(&format!(
            "Reviewers for `{owner}` (comma-separated GitHub usernames)"
        ))
        .with_default(&default)
        .with_help_message("Leave empty to request no reviews")
        .prompt()
        .map_err(describe)?;

        return Ok(parse_list(&answer));
    }

    let member_options = merge_with_existing(members, current);
    let member_defaults = indices_of(&member_options, current);

    let mut selected = MultiSelect::new(&format!("Reviewers for `{owner}`"), member_options)
        .with_default(&member_defaults)
        .with_page_size(15)
        .with_help_message(PROMPT_HINT)
        .prompt()
        .map_err(describe)?;

    let extra = Text::new("Any reviewers missing from that list? (comma-separated, empty to skip)")
        .with_default("")
        .prompt()
        .map_err(describe)?;

    selected.extend(parse_list(&extra));

    dedup(&mut selected);

    Ok(selected)
}

/// Appends configured values that GitHub no longer returns (renamed or
/// deleted repositories, external collaborators) and sorts the result.
fn merge_with_existing(mut items: Vec<String>, existing: &[String]) -> Vec<String> {
    for value in existing {
        if !items.iter().any(|item| item.eq_ignore_ascii_case(value)) {
            items.push(value.clone());
        }
    }

    items.sort_by_key(|item| item.to_lowercase());
    items
}

fn indices_of(options: &[String], chosen: &[String]) -> Vec<usize> {
    options
        .iter()
        .enumerate()
        .filter(|(_, option)| {
            chosen
                .iter()
                .any(|value| value.eq_ignore_ascii_case(option))
        })
        .map(|(index, _)| index)
        .collect()
}

fn parse_list(input: &str) -> Vec<String> {
    let mut values: Vec<String> = input
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(String::from)
        .collect();

    dedup(&mut values);

    values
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

fn describe(err: InquireError) -> String {
    match err {
        InquireError::OperationCanceled | InquireError::OperationInterrupted => {
            "Aborted, config unchanged".to_string()
        }
        InquireError::NotTTY => TTY_REQUIRED.to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::client::ClientError;

    struct FakeClient {
        repos: Result<Vec<String>, String>,
    }

    impl GithubClient for FakeClient {
        async fn compare(
            &self,
            _owner: &str,
            _repo: &str,
            _base: &str,
            _head: &str,
        ) -> Result<u64, ClientError> {
            Ok(0)
        }

        async fn open_prs(
            &self,
            _owner: &str,
            _repo: &str,
            _base: &str,
            _head: &str,
        ) -> Result<Vec<u64>, ClientError> {
            Ok(vec![])
        }

        async fn create_pr(
            &self,
            _owner: &str,
            _repo: &str,
            _title: &str,
            _base: &str,
            _head: &str,
        ) -> Result<u64, ClientError> {
            Ok(1)
        }

        async fn request_reviews(
            &self,
            _owner: &str,
            _repo: &str,
            _pr: u64,
            _reviewers: &[String],
        ) -> Result<(), ClientError> {
            Ok(())
        }

        async fn repos(&self, _owner: &str) -> Result<Vec<String>, ClientError> {
            self.repos
                .clone()
                .map_err(|message| ClientError { message })
        }

        async fn members(&self, _owner: &str) -> Result<Vec<String>, ClientError> {
            Ok(vec![])
        }
    }

    fn temp_config(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("relgen-editor-{name}-{}.toml", std::process::id()))
    }

    #[tokio::test]
    async fn fails_when_the_owner_has_no_repositories() {
        let gh = GitHub {
            client: FakeClient { repos: Ok(vec![]) },
        };
        let path = temp_config("empty");

        let err = choose_and_save(&gh, "acme", Some(&path))
            .await
            .expect_err("an owner without repositories should fail");

        assert!(
            err.contains("No repositories found"),
            "unexpected message: {err}"
        );
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn propagates_repository_listing_errors() {
        let gh = GitHub {
            client: FakeClient {
                repos: Err("boom".to_string()),
            },
        };
        let path = temp_config("error");

        let err = choose_and_save(&gh, "acme", Some(&path))
            .await
            .expect_err("listing errors should be surfaced");

        assert_eq!(err, "boom");
        assert!(!path.exists());
    }

    #[test]
    fn describe_maps_cancellation_and_tty_errors() {
        assert_eq!(
            describe(InquireError::OperationCanceled),
            "Aborted, config unchanged"
        );
        assert_eq!(
            describe(InquireError::OperationInterrupted),
            "Aborted, config unchanged"
        );
        assert_eq!(describe(InquireError::NotTTY), TTY_REQUIRED);
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn merge_keeps_configured_values_missing_from_github() {
        let merged = merge_with_existing(strings(&["api", "web"]), &strings(&["legacy"]));

        assert_eq!(merged, ["api", "legacy", "web"]);
    }

    #[test]
    fn merge_drops_duplicates_case_insensitively() {
        let merged = merge_with_existing(strings(&["API", "web"]), &strings(&["api"]));

        assert_eq!(merged, ["API", "web"]);
    }

    #[test]
    fn merge_sorts_case_insensitively() {
        let merged = merge_with_existing(strings(&["Web", "api"]), &[]);

        assert_eq!(merged, ["api", "Web"]);
    }

    #[test]
    fn indices_of_matches_case_insensitively() {
        let options = strings(&["api", "web", "worker"]);

        assert_eq!(indices_of(&options, &strings(&["WEB", "api"])), [0, 1]);
    }

    #[test]
    fn indices_of_ignores_values_outside_the_options() {
        let options = strings(&["api"]);

        assert_eq!(
            indices_of(&options, &strings(&["gone"])),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn parse_list_trims_and_drops_empty_entries() {
        assert_eq!(parse_list(" alice, bob ,, "), ["alice", "bob"]);
    }

    #[test]
    fn parse_list_removes_duplicates() {
        assert_eq!(parse_list("alice, Alice"), ["alice"]);
    }

    #[test]
    fn empty_input_parses_to_no_reviewers() {
        assert!(parse_list("").is_empty());
    }
}
