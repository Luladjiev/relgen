use crate::models::args::{Args, Command, ConfigAction};
use crate::models::config::{Config, OwnerConfig};
use clap::Parser;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

fn config_with(owner: &str, repos: &[&str], reviewers: &[&str]) -> Config {
    Config {
        owners: BTreeMap::from([(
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

fn release_for(owner: &str) -> crate::models::args::Release {
    args_for(owner).release().expect("args should be complete")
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

    let release = args.release().expect("args should be complete");

    assert_eq!(release.base, "master");
    assert_eq!(release.head, "slave");
    assert_eq!(release.owner, "coolOrg");
    assert_eq!(release.repo, ["example/repo", "example/another-repo"]);
    assert_eq!(release.reviewer, ["JohnDoe"]);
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
fn release_requires_base_head_and_owner() {
    let args = Args::parse_from(["relgen"]);

    let err = args
        .release()
        .expect_err("release args should be incomplete");

    assert!(err.contains("--base"), "unexpected message: {err}");
    assert!(err.contains("--head"), "unexpected message: {err}");
    assert!(err.contains("--owner"), "unexpected message: {err}");
}

#[test]
fn parses_the_config_set_subcommand_without_release_args() {
    let args = Args::parse_from([
        "relgen",
        "config",
        "set",
        "--owner",
        "acme",
        "--config",
        "custom.toml",
    ]);

    let Some(Command::Config {
        action: ConfigAction::Set(set),
    }) = args.command
    else {
        panic!("expected the config set subcommand");
    };

    assert_eq!(set.owner, "acme");
    assert_eq!(set.config, Some(PathBuf::from("custom.toml")));
}

#[test]
fn config_set_defaults_to_the_default_config_path() {
    let args = Args::parse_from(["relgen", "config", "set", "--owner", "acme"]);

    let Some(Command::Config {
        action: ConfigAction::Set(set),
    }) = args.command
    else {
        panic!("expected the config set subcommand");
    };

    assert_eq!(set.config, None);
}

#[test]
fn parses_the_config_show_subcommand_without_release_args() {
    let args = Args::parse_from(["relgen", "config", "show", "--config", "custom.toml"]);

    let Some(Command::Config {
        action: ConfigAction::Show(show),
    }) = args.command
    else {
        panic!("expected the config show subcommand");
    };

    assert_eq!(show.config, Some(PathBuf::from("custom.toml")));
}

#[test]
fn config_show_defaults_to_the_default_config_path() {
    let args = Args::parse_from(["relgen", "config", "show"]);

    let Some(Command::Config {
        action: ConfigAction::Show(show),
    }) = args.command
    else {
        panic!("expected the config show subcommand");
    };

    assert_eq!(show.config, None);
}

#[test]
fn config_fills_lists_for_the_given_owner() {
    let mut release = release_for("coolOrg");

    release.apply_config(config_with("coolOrg", &["api", "web"], &["alice"]));

    assert_eq!(release.repo, ["api", "web"]);
    assert_eq!(release.reviewer, ["alice"]);
}

#[test]
fn config_of_another_owner_is_ignored() {
    let mut release = release_for("coolOrg");

    release.apply_config(config_with("otherOrg", &["api"], &["alice"]));

    assert!(release.repo.is_empty());
    assert!(release.reviewer.is_empty());
    assert!(release.validate().is_err());
}

#[test]
fn owner_section_is_matched_case_insensitively() {
    let mut release = release_for("coolOrg");

    release.apply_config(config_with("CoolOrg", &["api"], &["alice"]));

    assert_eq!(release.repo, ["api"]);
    assert_eq!(release.reviewer, ["alice"]);
}

#[test]
fn cli_lists_override_config() {
    let mut argv = vec![
        "relgen", "--base", "master", "--head", "main", "--owner", "coolOrg",
    ];
    argv.extend(["--repo", "cli/repo", "--reviewer", "Carol"]);

    let mut release = Args::parse_from(argv)
        .release()
        .expect("args should be complete");
    release.apply_config(config_with("coolOrg", &["from-config"], &["alice"]));

    assert_eq!(release.repo, ["cli/repo"]);
    assert_eq!(release.reviewer, ["Carol"]);
}

#[test]
fn config_and_cli_are_merged_per_list() {
    let mut argv = vec![
        "relgen", "--base", "master", "--head", "main", "--owner", "coolOrg",
    ];
    argv.extend(["--repo", "api"]);

    let mut release = Args::parse_from(argv)
        .release()
        .expect("args should be complete");
    release.apply_config(config_with("coolOrg", &["web"], &["alice"]));

    assert_eq!(release.repo, ["api"]);
    assert_eq!(release.reviewer, ["alice"]);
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
    argv.extend(["--repo", "web", "--repo", "API"]);

    let mut release = Args::parse_from(argv)
        .release()
        .expect("args should be complete");
    release.apply_config(Config::default());

    assert_eq!(release.repo, ["api", "web"]);
    assert_eq!(release.reviewer, ["alice"]);
}

#[test]
fn validate_requires_at_least_one_repo() {
    let mut release = release_for("coolOrg");

    let err = release.validate().expect_err("empty repo list should fail");
    assert!(err.contains("coolOrg"), "unexpected message: {err}");
    assert!(
        err.contains("[owners.coolOrg]"),
        "unexpected message: {err}"
    );

    release.apply_config(config_with("coolOrg", &["api"], &[]));
    assert!(release.validate().is_ok());
}
