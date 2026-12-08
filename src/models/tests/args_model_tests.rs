use crate::models::args::Args;
use crate::models::config::{Config, OwnerConfig};
use clap::Parser;
use std::collections::HashMap;
use std::path::PathBuf;

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

fn config_with(owner: &str, repos: &[&str], reviewers: &[&str]) -> Config {
    Config {
        owners: HashMap::from([(
            owner.to_string(),
            OwnerConfig {
                repos: strings(repos),
                reviewers: strings(reviewers),
            },
        )]),
    }
}

fn args_for(owner: &str) -> Args {
    Args::parse_from([
        "relgen", "--base", "master", "--head", "main", "--owner", owner,
    ])
}

#[test]
fn test_parse_args() {
    let args = Args::parse_from([
        "relgen",
        "--base",
        "master",
        "--head",
        "slave",
        "--owner",
        "coolOrg",
        "--repo",
        "example/repo",
        "--repo",
        "example/another-repo",
        "--reviewer",
        "JohnDoe",
    ]);

    assert_eq!(args.base, "master");
    assert_eq!(args.head, "slave");
    assert_eq!(args.owner, "coolOrg");
    assert_eq!(args.repo, ["example/repo", "example/another-repo"]);
    assert_eq!(args.reviewer, ["JohnDoe"]);
}

#[test]
fn test_parse_args_config_flag() {
    let mut argv = vec![
        "relgen", "--base", "master", "--head", "main", "--owner", "coolOrg",
    ];
    argv.extend(["--config", "relgen.toml"]);

    let args = Args::parse_from(argv);

    assert_eq!(args.config, Some(PathBuf::from("relgen.toml")));
}

#[test]
fn config_fills_lists_for_the_given_owner() {
    let mut args = args_for("coolOrg");

    args.apply_config(config_with("coolOrg", &["api", "web"], &["alice"]));

    assert_eq!(args.repo, ["api", "web"]);
    assert_eq!(args.reviewer, ["alice"]);
}

#[test]
fn config_of_another_owner_is_ignored() {
    let mut args = args_for("coolOrg");

    args.apply_config(config_with("otherOrg", &["api"], &["alice"]));

    assert!(args.repo.is_empty());
    assert!(args.reviewer.is_empty());
    assert!(args.validate().is_err());
}

#[test]
fn owner_section_is_matched_case_insensitively() {
    let mut args = args_for("coolOrg");

    args.apply_config(config_with("CoolOrg", &["api"], &["alice"]));

    assert_eq!(args.repo, ["api"]);
    assert_eq!(args.reviewer, ["alice"]);
}

#[test]
fn cli_lists_override_config() {
    let mut argv = vec![
        "relgen", "--base", "master", "--head", "main", "--owner", "coolOrg",
    ];
    argv.extend(["--repo", "cli/repo", "--reviewer", "Carol"]);

    let mut args = Args::parse_from(argv);
    args.apply_config(config_with("coolOrg", &["from-config"], &["alice"]));

    assert_eq!(args.repo, ["cli/repo"]);
    assert_eq!(args.reviewer, ["Carol"]);
}

#[test]
fn config_and_cli_are_merged_per_list() {
    let mut argv = vec![
        "relgen", "--base", "master", "--head", "main", "--owner", "coolOrg",
    ];
    argv.extend(["--repo", "api"]);

    let mut args = Args::parse_from(argv);
    args.apply_config(config_with("coolOrg", &["web"], &["alice"]));

    assert_eq!(args.repo, ["api"]);
    assert_eq!(args.reviewer, ["alice"]);
}

#[test]
fn apply_config_removes_duplicates() {
    let mut argv = vec![
        "relgen",
        "--base",
        "master",
        "--head",
        "main",
        "--owner",
        "coolOrg",
        "--repo",
        "api",
        "--repo",
        "api",
        "--reviewer",
        "alice",
        "--reviewer",
        "alice",
    ];
    argv.extend(["--repo", "web"]);

    let mut args = Args::parse_from(argv);
    args.apply_config(Config::default());

    assert_eq!(args.repo, ["api", "web"]);
    assert_eq!(args.reviewer, ["alice"]);
}

#[test]
fn validate_requires_at_least_one_repo() {
    let mut args = args_for("coolOrg");

    let err = args.validate().expect_err("empty repo list should fail");
    assert!(err.contains("coolOrg"), "unexpected message: {err}");
    assert!(
        err.contains("[owners.coolOrg]"),
        "unexpected message: {err}"
    );

    args.apply_config(config_with("coolOrg", &["api"], &[]));
    assert!(args.validate().is_ok());
}
