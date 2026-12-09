use crate::models::config::Config;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SAMPLE: &str = r#"
[owners.acme]
repos = ["api", "web"]
reviewers = ["alice", "bob"]

[owners.other-org]
repos = ["service"]
reviewers = ["carol"]
"#;

fn temp_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time is before the unix epoch")
        .as_nanos();

    std::env::temp_dir().join(format!("relgen-{name}-{}-{nanos}.toml", std::process::id()))
}

#[test]
fn config_parses_owners() {
    let config: Config = toml::from_str(SAMPLE).expect("config should parse");

    assert_eq!(config.owners.len(), 2);
    assert_eq!(config.for_owner("acme").repos, ["api", "web"]);
    assert_eq!(config.for_owner("acme").reviewers, ["alice", "bob"]);
    assert_eq!(config.for_owner("other-org").repos, ["service"]);
    assert_eq!(config.for_owner("other-org").reviewers, ["carol"]);
}

#[test]
fn owner_lookup_is_case_insensitive() {
    let config: Config = toml::from_str(SAMPLE).expect("config should parse");

    assert_eq!(config.for_owner("ACME").repos, ["api", "web"]);
}

#[test]
fn unknown_owner_has_empty_lists() {
    let config: Config = toml::from_str(SAMPLE).expect("config should parse");
    let owner = config.for_owner("nobody");

    assert!(owner.repos.is_empty());
    assert!(owner.reviewers.is_empty());
}

#[test]
fn config_accepts_singular_key_aliases() {
    let config: Config = toml::from_str(
        r#"
        [owners.acme]
        repo = ["api"]
        reviewer = ["alice"]
        "#,
    )
    .expect("config should parse");

    assert_eq!(config.for_owner("acme").repos, ["api"]);
    assert_eq!(config.for_owner("acme").reviewers, ["alice"]);
}

#[test]
fn config_defaults_to_no_owners() {
    let config: Config = toml::from_str("").expect("empty config should parse");

    assert!(config.owners.is_empty());
}

#[test]
fn config_rejects_lists_outside_an_owner_section() {
    assert!(toml::from_str::<Config>("repos = [\"api\"]").is_err());
}

#[test]
fn config_rejects_unknown_keys_in_an_owner_section() {
    assert!(toml::from_str::<Config>("[owners.acme]\ntypo = true").is_err());
}

#[test]
fn load_from_reads_the_explicit_path() {
    let path = temp_path("explicit");
    fs::write(&path, SAMPLE).expect("temp config should be written");

    let config = Config::load_from(Some(&path)).expect("config should load");

    fs::remove_file(&path).ok();

    assert_eq!(config.for_owner("acme").repos, ["api", "web"]);
    assert_eq!(config.for_owner("other-org").reviewers, ["carol"]);
}

#[test]
fn load_from_fails_on_a_missing_explicit_path() {
    let path = temp_path("missing");

    let err = Config::load_from(Some(&path)).expect_err("missing explicit config should fail");

    assert!(
        err.message.contains("Failed to read config file"),
        "unexpected message: {}",
        err.message
    );
}

#[test]
fn load_from_fails_on_a_malformed_file() {
    let path = temp_path("malformed");
    fs::write(&path, "[owners.acme]\nrepos = [\n").expect("temp config should be written");

    let err = Config::load_from(Some(&path)).expect_err("malformed config should fail");

    fs::remove_file(&path).ok();

    assert!(
        err.message.contains("Failed to parse config file"),
        "unexpected message: {}",
        err.message
    );
}

#[test]
fn default_path_is_relgen_toml_in_the_home_directory() {
    if let Some(path) = Config::default_path() {
        assert_eq!(
            path.file_name().and_then(|name| name.to_str()),
            Some(".relgen.toml")
        );
        assert_eq!(path.parent(), dirs::home_dir().as_deref());
    }
}

#[test]
fn set_owner_replaces_an_existing_section_case_insensitively() {
    let mut config: Config = toml::from_str(SAMPLE).expect("config should parse");

    config.set_owner("ACME", vec!["worker".to_string()], vec!["dave".to_string()]);

    assert_eq!(config.owners.len(), 2);
    assert_eq!(config.for_owner("acme").repos, ["worker"]);
    assert_eq!(config.for_owner("acme").reviewers, ["dave"]);
    assert_eq!(config.for_owner("other-org").repos, ["service"]);
}

#[test]
fn set_owner_keeps_the_other_sections() {
    let mut config: Config = toml::from_str(SAMPLE).expect("config should parse");

    config.set_owner("new-org", vec!["api".to_string()], vec![]);

    assert_eq!(config.owners.len(), 3);
    assert_eq!(config.for_owner("acme").repos, ["api", "web"]);
    assert_eq!(config.for_owner("new-org").repos, ["api"]);
    assert!(config.for_owner("new-org").reviewers.is_empty());
}

#[test]
fn save_at_round_trips_through_toml() {
    let path = temp_path("save");
    let mut config = Config::default();
    config.set_owner("acme", vec!["api".to_string()], vec!["alice".to_string()]);

    config.save_at(&path).expect("config should be written");

    let loaded = Config::load_from(Some(&path)).expect("config should load");

    fs::remove_file(&path).ok();

    assert_eq!(loaded.for_owner("acme").repos, ["api"]);
    assert_eq!(loaded.for_owner("acme").reviewers, ["alice"]);
}

#[test]
fn saved_config_uses_the_owner_table_and_skips_empty_lists() {
    let mut config = Config::default();
    config.set_owner("acme", vec!["api".to_string()], vec![]);

    let contents = toml::to_string_pretty(&config).expect("config should encode");

    assert!(
        contents.contains("[owners.acme]"),
        "unexpected output: {contents}"
    );
    assert!(
        contents.contains("repos = [\"api\"]"),
        "unexpected output: {contents}"
    );
    assert!(
        !contents.contains("reviewers"),
        "unexpected output: {contents}"
    );
}

#[test]
fn load_or_default_treats_a_missing_file_as_empty() {
    let path = temp_path("absent");

    let config = Config::load_or_default(&path).expect("missing file should not fail");

    assert!(config.owners.is_empty());
}

#[test]
fn resolve_path_prefers_the_explicit_path() {
    let path = Config::resolve_path(Some(Path::new("custom.toml"))).expect("path should resolve");

    assert_eq!(path, PathBuf::from("custom.toml"));
}

#[test]
fn resolve_path_falls_back_to_the_default_path() {
    let path = Config::resolve_path(None).expect("path should resolve");

    assert_eq!(
        path,
        Config::default_path().expect("home directory should resolve")
    );
}
