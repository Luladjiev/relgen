use crate::github::client::{ClientError, GithubClient};
use octocrab::models::Repository;
use octocrab::params::State;
use octocrab::{Octocrab, Page};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct Response {
    pub total_commits: u64,
}

pub struct OctocrabClient {
    pub octocrab: Octocrab,
}

impl GithubClient for OctocrabClient {
    async fn compare(
        &self,
        owner: &str,
        repo: &str,
        base: &str,
        head: &str,
    ) -> Result<u64, ClientError> {
        let url = format!("/repos/{owner}/{repo}/compare/{base}...{head}");
        let response = self
            .octocrab
            .get::<Response, _, ()>(url, None)
            .await
            .map_err(|err| ClientError {
                message: format!("Failed to compare commits in {repo}: {}", describe(err)),
            })?;

        Ok(response.total_commits)
    }

    async fn open_prs(
        &self,
        owner: &str,
        repo: &str,
        base: &str,
        head: &str,
    ) -> Result<Vec<u64>, ClientError> {
        let response = self
            .octocrab
            .pulls(owner, repo)
            .list()
            .state(State::Open)
            .base(base)
            .head(format!("{owner}:{head}"))
            .send()
            .await
            .map_err(|err| ClientError {
                message: format!("Failed to list open PRs in {repo}: {}", describe(err)),
            })?;

        Ok(response.items.iter().map(|pr| pr.number).collect())
    }

    async fn create_pr(
        &self,
        owner: &str,
        repo: &str,
        title: &str,
        base: &str,
        head: &str,
    ) -> Result<u64, ClientError> {
        let response = self
            .octocrab
            .pulls(owner, repo)
            .create(title, head, base)
            .send()
            .await
            .map_err(|err| ClientError {
                message: format!("Failed to create PR in {repo}: {}", describe(err)),
            })?;

        Ok(response.number)
    }

    async fn request_reviews(
        &self,
        owner: &str,
        repo: &str,
        pr: u64,
        reviewers: &[String],
    ) -> Result<(), ClientError> {
        self.octocrab
            .pulls(owner, repo)
            .request_reviews(pr, reviewers, [])
            .await
            .map_err(|err| ClientError {
                message: format!(
                    "Failed to request reviews for PR {pr} in {repo}: {}",
                    describe(err)
                ),
            })?;

        Ok(())
    }

    async fn repos(&self, owner: &str) -> Result<Vec<String>, ClientError> {
        let page = match self
            .octocrab
            .orgs(owner)
            .list_repos()
            .per_page(100u8)
            .send()
            .await
        {
            Ok(page) => page,
            Err(err) if is_not_found(&err) => self
                .octocrab
                .get::<Page<Repository>, _, _>(
                    format!("/users/{owner}/repos"),
                    Some(&ListParams { per_page: 100 }),
                )
                .await
                .map_err(|err| ClientError {
                    message: format!("Failed to list repositories of {owner}: {}", describe(err)),
                })?,
            Err(err) => {
                return Err(ClientError {
                    message: format!("Failed to list repositories of {owner}: {}", describe(err)),
                })
            }
        };

        let all = self
            .octocrab
            .all_pages(page)
            .await
            .map_err(|err| ClientError {
                message: format!("Failed to list repositories of {owner}: {}", describe(err)),
            })?;

        Ok(sorted(all.into_iter().map(|repo| repo.name)))
    }

    async fn members(&self, owner: &str) -> Result<Vec<String>, ClientError> {
        let page = self
            .octocrab
            .orgs(owner)
            .list_members()
            .per_page(100u8)
            .send()
            .await
            .map_err(|err| ClientError {
                message: format!("Failed to list members of {owner}: {}", describe(err)),
            })?;

        let all = self
            .octocrab
            .all_pages(page)
            .await
            .map_err(|err| ClientError {
                message: format!("Failed to list members of {owner}: {}", describe(err)),
            })?;

        Ok(sorted(all.into_iter().map(|author| author.login)))
    }
}

#[derive(Serialize)]
struct ListParams {
    per_page: u8,
}

fn is_not_found(err: &octocrab::Error) -> bool {
    matches!(err, octocrab::Error::GitHub { source, .. } if source.status_code.as_u16() == 404)
}

fn sorted(values: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut values: Vec<String> = values.into_iter().collect();
    values.sort_by_key(|value| value.to_lowercase());
    values
}

fn describe(err: octocrab::Error) -> String {
    match err {
        octocrab::Error::GitHub { source, .. } => source.to_string(),
        other => other.to_string(),
    }
}
