use super::references::*;
use super::*;
use std::path::PathBuf;
fn fixture_root(name: &str) -> PathBuf {
    no_mistakes_rule_kernel::paths::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/config-path-references")
            .join(name),
    )
}

#[test]
fn glob_references_default_to_config_file_directory() {
    let root = fixture_root("fixture");
    let opts = Options {
        allow_globs: true,
        ..Default::default()
    };
    let rel_files = vec!["config/existing.json".to_string()];

    assert!(reference_exists(
        &root,
        &root.join("config/app.yml"),
        &opts,
        "*.json",
        &rel_files
    )
    .unwrap());
}

#[test]
fn glob_reference_patterns_handle_root_base_and_root_level_configs() {
    let root = fixture_root("fixture");
    let root_opts = Options {
        allow_globs: true,
        base_dir: BaseDir::Root,
        ..Default::default()
    };
    let config_file_opts = Options {
        allow_globs: true,
        ..Default::default()
    };

    assert_eq!(
        reference_pattern(&root, &root.join("config/app.yml"), &root_opts, "src/*.ts"),
        "src/*.ts"
    );
    assert_eq!(
        reference_pattern(&root, &root.join("app.yml"), &config_file_opts, "*.json"),
        "*.json"
    );
    assert_eq!(
        reference_pattern(&root, Path::new(""), &config_file_opts, "*.json"),
        "*.json"
    );
}

#[test]
fn glob_reference_patterns_normalize_relative_segments_and_escape_config_dirs() {
    let root = fixture_root("fixture");
    let opts = Options {
        allow_globs: true,
        ..Default::default()
    };
    let rel_files = vec![
        "schemas/user.json".to_string(),
        "apps/[tenant]/foo.json".to_string(),
    ];

    assert!(reference_exists(
        &root,
        &root.join("config/app.yml"),
        &opts,
        "../schemas/*.json",
        &rel_files
    )
    .unwrap());
    assert_eq!(
        reference_pattern(
            &root,
            &root.join("config/app.yml"),
            &opts,
            "../../secrets/*.json"
        ),
        "../secrets/*.json"
    );
    assert_eq!(
        reference_pattern(
            &root,
            &root.join("apps/[tenant]/config.yml"),
            &opts,
            "*.json"
        ),
        r#"apps/\[tenant\]/*.json"#
    );
    assert!(reference_exists(
        &root,
        &root.join("apps/[tenant]/config.yml"),
        &opts,
        "*.json",
        &rel_files
    )
    .unwrap());
}

#[test]
fn invalid_glob_references_surface_errors() {
    let root = fixture_root("fixture");
    let opts = Options {
        allow_globs: true,
        ..Default::default()
    };

    assert!(reference_exists(&root, &root.join("config/app.yml"), &opts, "{", &[]).is_err());
}

#[test]
fn brace_alternates_are_treated_as_globs() {
    let root = fixture_root("fixture");
    let opts = Options {
        allow_globs: true,
        ..Default::default()
    };
    let rel_files = vec!["config/existing.json".to_string()];

    assert!(reference_exists(
        &root,
        &root.join("config/app.yml"),
        &opts,
        "{existing,missing}.json",
        &rel_files
    )
    .unwrap());
}

#[test]
fn existing_literal_paths_with_glob_metacharacters_win_before_glob_matching() {
    let root = fixture_root("fixture");
    let opts = Options {
        allow_globs: true,
        base_dir: BaseDir::Root,
        ..Default::default()
    };

    assert!(reference_exists(
        &root,
        &root.join("config/app.yml"),
        &opts,
        "schemas/[tenant].json",
        &["schemas/[tenant].json".to_string()]
    )
    .unwrap());
}

#[test]
fn bracketed_references_are_literals_when_missing() {
    let root = fixture_root("fixture");
    let opts = Options {
        allow_globs: true,
        base_dir: BaseDir::Root,
        ..Default::default()
    };
    let rel_files = vec!["schemas/t.json".to_string()];

    assert!(!reference_exists(
        &root,
        &root.join("config/app.yml"),
        &opts,
        "schemas/[missing].json",
        &rel_files
    )
    .unwrap());
}

#[test]
fn escaped_glob_metacharacters_do_not_enable_glob_matching() {
    assert!(!has_glob_metachar(r"schemas/\*.json"));
    assert!(!has_glob_metachar(r"schemas/\?.json"));
    assert!(!has_glob_metachar(r"schemas/path\"));
    assert!(has_glob_metachar("schemas/{tenant,default}.json"));
    assert!(has_glob_metachar("schemas/?.json"));
}

#[test]
fn literal_references_outside_the_repository_do_not_exist_for_this_rule() {
    let root = fixture_root("fixture");
    let opts = Options::default();

    assert!(!reference_exists(
        &root,
        &root.join("config/app.yml"),
        &opts,
        "../../../../../Cargo.toml",
        &[]
    )
    .unwrap());
}

#[test]
fn literal_references_ignore_untracked_files_and_directories() {
    let root = fixture_root("fixture").join("cases/untracked-literals");
    let config = root.join("config.yml");

    assert!(!reference_exists(&root, &config, &Options::default(), "untracked.json", &[]).unwrap());
    assert!(!reference_exists(&root, &config, &Options::default(), "untracked-dir", &[],).unwrap());
}

#[test]
fn extracts_only_string_or_sequence_values_at_config_keys() {
    let value: serde_yaml::Value = serde_yaml::from_str(
        r#"
paths:
  sequence: [one.json, 2]
  object:
    nested: true
"#,
    )
    .unwrap();

    assert_eq!(values_at_key(&value, "paths.missing"), vec![]);
    assert_eq!(
        values_at_key(&value, "paths.sequence"),
        vec![(0, "one.json".to_string())]
    );
    assert_eq!(values_at_key(&value, "paths.object"), vec![]);
}

#[test]
fn can_resolve_references_from_repository_root() {
    let root = fixture_root("fixture");
    let opts = Options {
        base_dir: BaseDir::Root,
        ..Default::default()
    };

    assert!(reference_exists(
        &root,
        &root.join("config/app.yml"),
        &opts,
        "config/existing.json",
        &["config/existing.json".to_string()]
    )
    .unwrap());
}

#[test]
fn extract_covers_optional_and_empty_preset_shapes() {
    let knip: serde_yaml::Value = serde_yaml::from_str(
        r#"
workspaces:
  ".":
    entry: ["src/index.ts", "!src/generated.ts", "**/node_modules/**"]
  1: { entry: skipped }
"#,
    )
    .unwrap();
    let knip_refs: Vec<_> = presets::extract("knip", &knip)
        .into_iter()
        .map(|extracted| extracted.value)
        .collect();
    assert_eq!(knip_refs, vec!["src/index.ts".to_string()]);

    let empty: serde_yaml::Value = serde_yaml::from_str("updates: []").unwrap();
    assert!(presets::extract("dependabot", &empty).is_empty());
    assert!(presets::extract("unknown", &empty).is_empty());
    assert!(presets::extract("coverage-rules", &empty).is_empty());
    assert!(presets::extract("knip", &empty).is_empty());

    let coverage: serde_yaml::Value = serde_yaml::from_str(
        r#"
rules:
  - paths: src/**/*.ts
  - paths: "!vendor/**"
  - paths: { nested: true }
"#,
    )
    .unwrap();
    let coverage_refs: Vec<_> = presets::extract("coverage-rules", &coverage)
        .into_iter()
        .map(|extracted| extracted.value)
        .collect();
    assert_eq!(coverage_refs, vec!["src/**/*.ts".to_string()]);

    assert!(presets::matches_preset(
        "oxlintrc",
        ".oxlintrc.json",
        "pkg/.oxlintrc.json"
    ));
    assert!(!presets::matches_preset(
        "dependabot",
        "dependabot.yml",
        "dependabot.yml"
    ));
    assert!(presets::matches_preset(
        "no-mistakes",
        ".no-mistakes.yml",
        ".no-mistakes.yml"
    ));
    for path in [
        ".no-mistakes/rules/base.yml",
        ".no-mistakes/tests/vitest/base.yaml",
        ".no-mistakes/checks/paths.json",
        ".no-mistakes/effects/workers.jsonc",
        ".no-mistakes.json",
        ".no-mistakes.jsonc",
    ] {
        assert!(presets::matches_preset("no-mistakes", path, path), "{path}");
    }
    for path in [
        "packages/.no-mistakes/rules/base.yml",
        ".no-mistakes/rules/README.md",
        ".no-mistakes/rules/base.toml",
    ] {
        assert!(
            !presets::matches_preset("no-mistakes", path, path),
            "{path}"
        );
    }
    assert!(!presets::matches_preset(
        "no-mistakes",
        ".no-mistakes.yml",
        "packages/app/.no-mistakes.yml"
    ));
}

#[test]
fn glob_references_match_tracked_folders_and_reject_missing_ones() {
    let root = fixture_root("fixture");
    let opts = Options {
        allow_globs: true,
        base_dir: BaseDir::Root,
        ..Default::default()
    };
    let rel_files = vec![
        "apps/web/package.json".to_string(),
        "apps/api-service/package.json".to_string(),
    ];
    let config = root.join(".github/workflows/ci.yml");

    for present in [
        "./apps/*-service",
        "./apps/{web,api-service}",
        "apps/*-service",
        "apps/w*b",
        "./**/web",
        "./apps/*-service/",
    ] {
        assert!(
            folder_glob_exists(&root, &config, &opts, present, &rel_files).unwrap(),
            "expected {present} to match tracked folders"
        );
    }
    for missing in [
        "./apps/*-gone",
        "./apps/{gone,lost}",
        "apps/*-gone",
        "apps/z*b",
        "./*-service",
    ] {
        assert!(
            !folder_glob_exists(&root, &config, &opts, missing, &rel_files).unwrap(),
            "expected {missing} not to match tracked folders"
        );
    }
}

#[test]
fn file_glob_references_do_not_match_folders_only() {
    let root = fixture_root("fixture");
    let opts = Options {
        allow_globs: true,
        base_dir: BaseDir::Root,
        ..Default::default()
    };
    let rel_files = vec![
        "packages/web/docs/guide.md".to_string(),
        "apps/api-service/package.json".to_string(),
    ];
    let config = root.join(".no-mistakes.yml");

    assert!(!reference_exists(&root, &config, &opts, "packages/*/docs", &rel_files).unwrap());
    assert!(!reference_exists(&root, &config, &opts, "./apps/*-service", &rel_files).unwrap());
    assert!(reference_exists(&root, &config, &opts, "packages/*/docs/**", &rel_files).unwrap());
}
