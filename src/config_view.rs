use crate::models::config::Config;
use std::path::Path;

/// Renders what `relgen config show` prints: the contents of the config file as
/// they are on disk, so comments and formatting survive the round trip. The
/// file has to parse first, so the command never reports a config that a
/// release run would reject. The result always ends with a newline unless it is
/// empty.
pub fn render(explicit_config: Option<&Path>) -> Result<String, String> {
    let path = Config::resolve_path(explicit_config).map_err(|err| err.message)?;

    if !path.exists() {
        return Err(format!(
            "No config file at {}: create it with {}",
            path.display(),
            create_hint(&path, explicit_config.is_some())
        ));
    }

    let mut contents = Config::read_source(&path).map_err(|err| err.message)?;

    Config::parse(&contents, &path).map_err(|err| err.message)?;

    if !contents.is_empty() && !contents.ends_with('\n') {
        contents.push('\n');
    }

    Ok(contents)
}

/// The `relgen config set` invocation that creates `path`. An explicit
/// `--config` has to be repeated there, because plain `config set` writes the
/// default location instead.
fn create_hint(path: &Path, explicit: bool) -> String {
    if explicit {
        format!(
            "`relgen config set --owner <owner> --config {}`",
            path.display()
        )
    } else {
        "`relgen config set --owner <owner>`".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time is before the unix epoch")
            .as_nanos();

        std::env::temp_dir().join(format!(
            "relgen-view-{name}-{}-{nanos}.toml",
            std::process::id()
        ))
    }

    #[test]
    fn renders_the_contents_of_the_config_file() {
        let path = temp_path("contents");
        fs::write(&path, "# keep me\n[owners.acme]\nrepos = [\"api\"]\n")
            .expect("temp config should be written");

        let rendered = render(Some(&path)).expect("config should render");

        fs::remove_file(&path).ok();

        assert_eq!(rendered, "# keep me\n[owners.acme]\nrepos = [\"api\"]\n");
    }

    #[test]
    fn terminates_contents_without_a_final_newline() {
        let path = temp_path("no-newline");
        fs::write(&path, "[owners.acme]\nrepos = [\"api\"]")
            .expect("temp config should be written");

        let rendered = render(Some(&path)).expect("config should render");

        fs::remove_file(&path).ok();

        assert_eq!(rendered, "[owners.acme]\nrepos = [\"api\"]\n");
    }

    #[test]
    fn an_empty_file_renders_nothing() {
        let path = temp_path("empty");
        fs::write(&path, "").expect("temp config should be written");

        let rendered = render(Some(&path)).expect("config should render");

        fs::remove_file(&path).ok();

        assert!(rendered.is_empty());
    }

    #[test]
    fn a_missing_file_is_an_error() {
        let path = temp_path("absent");

        let err = render(Some(&path)).expect_err("a missing config should fail");

        assert!(
            err.contains("No config file at"),
            "unexpected message: {err}"
        );
        assert!(err.contains("config set"), "unexpected message: {err}");
        assert!(
            err.contains(&path.display().to_string()),
            "unexpected message: {err}"
        );
    }

    #[test]
    fn the_hint_repeats_an_explicit_config_path() {
        let path = Path::new("custom.toml");

        let hint = create_hint(path, true);

        assert_eq!(
            hint,
            "`relgen config set --owner <owner> --config custom.toml`"
        );
    }

    #[test]
    fn the_hint_keeps_the_default_location_without_an_explicit_path() {
        let hint = create_hint(Path::new("/home/you/.relgen.toml"), false);

        assert_eq!(hint, "`relgen config set --owner <owner>`");
    }

    #[test]
    fn refuses_a_file_that_does_not_parse() {
        let path = temp_path("malformed");
        fs::write(&path, "[owners.acme]\nrepos = [\n").expect("temp config should be written");

        let err = render(Some(&path)).expect_err("a malformed config should fail");

        fs::remove_file(&path).ok();

        assert!(
            err.contains("Failed to parse config file"),
            "unexpected message: {err}"
        );
    }

    #[test]
    fn refuses_a_file_with_unknown_keys() {
        let path = temp_path("unknown-key");
        fs::write(&path, "[owners.acme]\nrepso = [\"api\"]\n")
            .expect("temp config should be written");

        let err = render(Some(&path)).expect_err("typoed keys should fail");

        fs::remove_file(&path).ok();

        assert!(err.contains("repso"), "unexpected message: {err}");
    }
}
