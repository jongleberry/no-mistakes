use super::{validate, CacheSpec, Options};

fn spec(path: &str, lockfile: &str, parts: &[&str]) -> CacheSpec {
    CacheSpec {
        path: path.into(),
        lockfile: lockfile.into(),
        key_parts: parts.iter().map(|part| (*part).to_string()).collect(),
    }
}

fn policy(parts: &[&str]) -> Options {
    Options {
        caches: vec![spec(".cache/widgets", "widgets.lock", parts)],
        ..Options::default()
    }
}

fn policy_with(path: &str, lockfile: &str, parts: &[&str]) -> Options {
    Options {
        caches: vec![spec(path, lockfile, parts)],
        ..Options::default()
    }
}

#[test]
fn multiple_invalid_cache_options_are_reported_sorted() {
    let invalid = Options {
        forbidden_paths_message: Some("  ".into()),
        caches: vec![spec(".cache/widgets", "", &["os"])],
        forbidden_paths: vec![".cache/widgets".into()],
        ..Options::default()
    };
    let error = validate(&invalid).unwrap_err().to_string();
    let lines: Vec<_> = error.lines().collect();
    assert_eq!(lines.len(), 4, "{error}");
    let mut sorted = lines.clone();
    sorted.sort_unstable();
    assert_eq!(lines, sorted, "{error}");
    assert!(error.contains("options.caches[].lockfile"), "{error}");
    assert!(error.contains("options.caches[].keyParts"), "{error}");
    assert!(error.contains("options.forbiddenPaths"), "{error}");
    assert!(error.contains("options.forbiddenPathsMessage"), "{error}");
}

#[test]
fn duplicate_paths_and_undotted_fragments_are_rejected() {
    let duplicate = Options {
        caches: vec![
            spec(".cache/widgets", "widgets.lock", &["runner.os"]),
            spec("./.cache/widgets/", "orders.lock", &["runner.os"]),
        ],
        ..Options::default()
    };
    let error = validate(&duplicate).unwrap_err().to_string();
    assert!(error.contains("a unique cache path"), "{error}");
    let fragment = Options {
        caches: vec![spec(".cache/widgets", "widgets.lock", &["os"])],
        ..Options::default()
    };
    let error = validate(&fragment).unwrap_err().to_string();
    assert!(error.contains("dotted context fragment"), "{error}");
}

#[test]
fn forbidden_paths_options_validate_emptiness_duplicates_overlap_and_messages() {
    let empty_entry = Options {
        forbidden_paths: vec!["./".into()],
        ..Options::default()
    };
    let error = validate(&empty_entry).unwrap_err().to_string();
    assert!(error.contains("Expected a non-empty path"), "{error}");

    let duplicate = Options {
        forbidden_paths: vec![
            "~/.local/share/example-store".into(),
            "~/.local/share/example-store/".into(),
        ],
        ..Options::default()
    };
    let error = validate(&duplicate).unwrap_err().to_string();
    assert!(
        error.contains("Expected a unique forbidden path"),
        "{error}"
    );

    let overlap = Options {
        caches: vec![spec(".cache/widgets", "widgets.lock", &["runner.os"])],
        forbidden_paths: vec!["./.cache/widgets/".into()],
        ..Options::default()
    };
    let error = validate(&overlap).unwrap_err().to_string();
    assert!(
        error.contains("Expected a path absent from options.caches[].path"),
        "{error}"
    );

    let blank_message = Options {
        forbidden_paths: vec!["~/.local/share/example-store".into()],
        forbidden_paths_message: Some("   ".into()),
        ..Options::default()
    };
    let error = validate(&blank_message).unwrap_err().to_string();
    assert!(error.contains("Expected a non-empty message"), "{error}");

    let forbidden_only = Options {
        forbidden_paths: vec!["~/.local/share/example-store".into()],
        forbidden_paths_message: Some("Do not cache this path.".into()),
        ..Options::default()
    };
    assert!(validate(&forbidden_only).is_ok());
}

#[test]
fn option_paths_lockfiles_and_fragments_must_be_usable() {
    let path = validate(&policy_with("/", "widgets.lock", &["runner.os"]))
        .unwrap_err()
        .to_string();
    assert!(path.contains("options.caches[].path"), "{path}");

    let lockfile = validate(&policy_with(".cache/widgets", "./", &["runner.os"]))
        .unwrap_err()
        .to_string();
    assert!(lockfile.contains("options.caches[].lockfile"), "{lockfile}");

    let parts = validate(&policy(&[])).unwrap_err().to_string();
    assert!(
        parts.contains("at least one dotted context fragment"),
        "{parts}"
    );

    for fragment in ["1runner.os", "runner.", "runner.os.bad-name"] {
        let error = validate(&policy(&[fragment])).unwrap_err().to_string();
        assert!(
            error.contains("a dotted context fragment such as runner.os"),
            "{fragment}: {error}"
        );
    }
    assert!(validate(&policy(&["_runner.os_name.extra"])).is_ok());
}
