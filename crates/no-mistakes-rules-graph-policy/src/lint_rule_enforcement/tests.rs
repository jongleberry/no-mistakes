use super::*;
use no_mistakes_core::codebase::ts_source::FileInventory;

fn root() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/lint-rule-enforcement/fixture"),
    )
}

fn options(linter: Linter, name: &str) -> Options {
    Options {
        linter: Some(linter),
        config_file: Path::new("configs/validation").join(name),
        required_rules: BTreeSet::from(["no-var".to_string()]),
    }
}

#[test]
fn path_and_rule_configuration_are_required() {
    let valid = options(Linter::Oxlint, "positive-severities.json");
    for (options, diagnostic) in [
        (Options::default(), "linter"),
        (
            Options {
                config_file: "../outside.json".into(),
                ..options(Linter::Oxlint, "positive-severities.json")
            },
            "configFile",
        ),
        (
            Options {
                required_rules: BTreeSet::new(),
                ..options(Linter::Oxlint, "positive-severities.json")
            },
            "requiredRules",
        ),
        (
            Options {
                required_rules: BTreeSet::from(["no var".into()]),
                ..options(Linter::Oxlint, "positive-severities.json")
            },
            "requiredRules",
        ),
    ] {
        assert!(options
            .validate()
            .unwrap_err()
            .to_string()
            .contains(diagnostic));
    }
    let aliases = BTreeSet::from(["eslint/no-var".into(), "typescript/no-redeclare".into()]);
    Options {
        required_rules: aliases.clone(),
        ..options(Linter::Oxlint, "positive-severities.json")
    }
    .validate()
    .unwrap();
    assert!(Options {
        required_rules: aliases,
        ..options(Linter::Eslint, "flat-dynamic.mjs")
    }
    .validate()
    .is_err());
    valid.validate().unwrap();
}

#[test]
fn standalone_lint_check_combines_scope_severity_and_source_directives() {
    crate::tests::ensure_installed();
    let root = root();
    let options =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join("oxlint.yml")))
            .unwrap();
    let files = ["src/clean.js", "src/off.js", "src/line.js"].map(|file| root.join(file));
    let results = check_with_files(&root, &options, &files).unwrap();
    assert_eq!(
        results
            .iter()
            .map(|finding| finding.file.as_str())
            .collect::<Vec<_>>(),
        ["src/line.js", "src/off.js"]
    );
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let no_facts = check_prepared(&root, &options, &files[..1], &sources, None).unwrap();
    assert!(no_facts[0]
        .message
        .contains("lint directives could not be established"));
}

#[test]
fn proof_obeys_native_severity_aliases_and_exclusions() {
    let root = root();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let options = options(Linter::Oxlint, "positive-severities.json");
    let config = config::load(&root, &options, &sources).unwrap();
    let proven = |file: &str, id: &str| config.level(file, id).shortfall().is_none();
    for id in ["eslint/no-var", "no-proto", "prefer-const", "no-redeclare"] {
        assert!(proven("configs/validation/clean.js", id), "{id}");
    }
    for id in ["no-eval", "no-with", "missing", "custom/unsupported"] {
        assert!(!proven("configs/validation/clean.js", id), "{id}");
    }
    assert!(!proven("node_modules/lib.js", "no-var"));
    for file in [
        "configs/validation/off.js",
        "configs/validation/line.js",
        "configs/validation/dashed.js",
        "configs/validation/underscored.js",
    ] {
        assert!(!proven(file, "no-redeclare"), "{file}");
    }
}

#[test]
fn options_leave_only_their_own_rule_unproven() {
    let root = root();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let own = options(Linter::Oxlint, "unsupported-options.json");
    let config = config::load(&root, &own, &sources).unwrap();
    let detail = config
        .level("configs/validation/clean.js", "no-var")
        .shortfall();
    assert!(detail
        .unwrap()
        .message("no-var", "unsupported-options.json")
        .contains("set with options"));
}

#[test]
fn unsupported_oxlint_configs_leave_enforcement_unknown() {
    let root = root();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let cases = [
        ("not-object.json", "config object"),
        ("malformed.json", ""),
        ("ignore.json", "unsupported lint config setting"),
        ("environment-ignore.json", "unsupported lint config setting"),
        ("extends-type.json", "expected an array"),
        ("extends-item.json", "relative extends path"),
        ("extends-empty.json", "unsupported extends path"),
        ("extends-escape.json", "within the repository"),
        ("cycle.json", "cyclic"),
        ("expanded.json", "inheritance expands too many files"),
        ("overrides-type.json", "expected an array"),
        ("directory.json", ""),
        ("override-extends.json", "inherited overrides"),
        ("override-item.json", "override object"),
        ("override-no-files.json", "missing override files"),
        ("override-files-scalar.json", "files array"),
        ("override-files-empty.json", "empty files array"),
        ("override-files-value.json", "literal file pattern"),
        ("override-options.json", "unsupported lint config setting"),
        ("bad-rules.json", "rule map"),
        ("bad-severity.json", "unsupported lint severity"),
        ("empty-severity.json", "empty rule configuration"),
        ("duplicate-alias.json", "ambiguous lint rule aliases"),
        ("package-alias.json", "unsupported qualified Oxlint rule ID"),
        (
            "scoped-package-alias.json",
            "unsupported qualified Oxlint rule ID",
        ),
        ("wrong-format.txt", "expected JSON or JSONC"),
    ];
    assert_rejects(&root, &sources, Linter::Oxlint, &cases);
}

#[test]
fn unsupported_flat_configs_leave_enforcement_unknown() {
    let root = root();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let cases = [
        ("missing.mjs", ""),
        ("directory.json", ""),
        ("flat-directive.mjs", "unsupported config directives"),
        ("flat-parser.mjs", "unsupported lint config setting"),
        ("flat-dynamic.mjs", "literal config array"),
        ("flat-spread.mjs", "expected config object"),
        ("flat-nonobject.mjs", "expected config object"),
        ("flat-dynamic-value.mjs", "dynamic lint configuration"),
        ("flat-object-spread.mjs", "unsupported object spread"),
        ("flat-getter.mjs", "unsupported object property"),
        ("flat-computed.mjs", "unsupported object property"),
        ("flat-shorthand.mjs", "unsupported object property"),
        ("flat-duplicate.mjs", "ambiguous object key"),
        ("flat-prototype.mjs", "ambiguous object key"),
        ("flat-hole.mjs", "unsupported array element"),
        ("flat-null.mjs", "rule map"),
        ("flat-ignored.mjs", "unsupported lint config setting"),
        ("flat-prefix.mjs", "unsupported ESLint file prefix"),
        ("flat-lone-surrogate.mjs", "unsupported surrogate"),
        ("flat-lone-key.mjs", "UTF-8 literal key"),
        ("flat-nested.mjs", "nested too deeply"),
        ("flat-number.mjs", ""),
        ("flat-syntax.mjs", "syntax error: "),
    ];
    assert_rejects(&root, &sources, Linter::Eslint, &cases);
}

fn assert_rejects(root: &Path, sources: &SourceStore, linter: Linter, cases: &[(&str, &str)]) {
    for &(name, diagnostic) in cases {
        let error = config::load(root, &options(linter, name), sources)
            .err()
            .unwrap_or_else(|| panic!("{name} was proven"));
        assert!(
            format!("{error:#}").contains(diagnostic),
            "{name}: {error:#}"
        );
    }
}

#[test]
fn direct_check_reports_invalid_applications() {
    let root = root();
    let cases = [
        ("invalid-selector.yml", "unclosed"),
        ("invalid-options.yml", "unknown"),
        ("missing-options.yml", "configFile"),
        (
            "unsupported-rules.yml",
            "requiredRules must use supported lint rule IDs",
        ),
    ];
    for (file, diagnostic) in cases {
        crate::tests::ensure_installed();
        let bytes = std::fs::read(root.join("configs/validation").join(file)).unwrap();
        let config: NoMistakesConfig = serde_yaml::from_slice(&bytes).unwrap();
        let error = check_with_files(&root, &config, &[root.join("src/clean.js")]).unwrap_err();
        assert!(
            format!("{error:#}").contains(diagnostic),
            "{file}: {error:#}"
        );
    }
}

#[cfg(unix)]
#[test]
fn symlinked_oxlint_configs_stay_unproven() {
    let root = root();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    assert_rejects(
        &root,
        &sources,
        Linter::Oxlint,
        &[
            ("indirect.json", "no symlink components"),
            ("indirect-extends.json", "unsupported symlink"),
        ],
    );
}

#[test]
fn oxlint_override_exclusions_preserve_the_previous_level() {
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let config = config::load(
        &root(),
        &options(Linter::Oxlint, "exclusions.json"),
        &sources,
    )
    .unwrap();
    let proven = |file: &str, id: &str| {
        config
            .level(&format!("configs/validation/{file}"), id)
            .shortfall()
            .is_none()
    };
    for file in [
        "vendor/deep/a.ts",
        "deep/a.made.ts",
        "task.ts",
        "src/a.ts",
        "a.js",
    ] {
        assert!(proven(file, "no-var"), "{file}");
    }
    for file in ["vendor/manual.ts", "deep/task.ts", "src/deep/a.ts", "a.ts"] {
        assert!(!proven(file, "no-var"), "{file}");
    }
    assert!(proven("deep/a.js", "no-proto"));
    assert!(!proven("vendor/a.js", "no-proto"));
    for id in ["no-eval", "no-with"] {
        let reason = config
            .level("configs/validation/a.ts", id)
            .shortfall()
            .unwrap();
        assert!(reason
            .message(id, "exclusions.json")
            .contains("unsupported file glob"));
    }
}

#[test]
fn environment_settings_preserve_only_explicit_core_errors() {
    let root = root();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    for (kind, name, expected) in [
        (Linter::Oxlint, "environment.json", true),
        (Linter::Oxlint, "core-settings.json", true),
        (Linter::Legacy, "legacy-environment.json", true),
        (Linter::Eslint, "flat-globals.mjs", true),
        (Linter::Oxlint, "environment-extends.json", false),
        (Linter::Oxlint, "environment-override.json", false),
    ] {
        let config = config::load(&root, &options(kind, name), &sources).unwrap();
        let proven = |id| {
            config
                .level("configs/validation/clean.js", id)
                .shortfall()
                .is_none()
        };
        assert_eq!(proven("no-eval"), expected, "{name}");
        assert!(!proven("no-var"), "{name}");
    }
}

#[test]
fn disabled_globals_only_weaken_dependent_rules_in_matching_layers() {
    let root = root();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let load = |kind, name| config::load(&root, &options(kind, name), &sources).unwrap();
    let flat = load(Linter::Eslint, "flat-off.mjs");
    let proven = |file, rule| flat.level(file, rule).shortfall().is_none();
    for rule in ["no-new-func", "no-extend-native"] {
        assert!(!proven("src/clean.js", rule));
        assert!(proven("other/clean.js", rule));
        assert!(proven("src/restored.js", rule));
    }
    assert!(proven("src/array.js", "no-new-func"));
    assert!(!proven("src/array.js", "no-extend-native"));
    assert!(proven("src/clean.js", "prefer-object-spread"));
    assert!(proven("src/clean.js", "no-eval"));

    let legacy = load(Linter::Legacy, "legacy-off.json");
    let oxlint = load(Linter::Oxlint, "oxlint-off.json");
    let inherited = load(Linter::Oxlint, "oxlint-inherit-rules.json");
    let file = "configs/validation/clean.js";
    for rule in ["prefer-object-spread", "no-eval"] {
        assert!(legacy.level(file, rule).shortfall().is_some());
        assert!(oxlint.level(file, rule).shortfall().is_some());
        assert!(inherited.level(file, rule).shortfall().is_none());
    }
    for rule in ["no-extend-native", "no-redeclare"] {
        assert!(legacy.level(file, rule).shortfall().is_some());
        assert!(oxlint.level(file, rule).shortfall().is_none());
    }
    assert!(legacy.level(file, "no-new-func").shortfall().is_none());
    assert!(oxlint.level(file, "no-new-func").shortfall().is_none());
}

#[test]
fn standalone_lint_fact_collection_stays_in_vitest_scope() {
    crate::tests::ensure_installed();
    let saved = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/vitest-default-excludes/lint-prerequisite"),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&saved);
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(fixture.path());
    let selected = root.join("vitest.config.mjs");
    let unrelated = root.join("factories.mjs");
    let config = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&root.join("repository-lint.yml")),
    )
    .unwrap();
    no_mistakes_core::ast::begin_parse_count(&root);
    let findings = no_mistakes_core::codebase::rules::vitest_default_excludes::check_with_files(
        &root,
        &config,
        &[selected.clone(), unrelated.clone()],
    );
    let parses = no_mistakes_core::ast::finish_parse_count(&root);
    assert!(findings.unwrap().is_empty());
    assert_eq!(parses.get(&selected), Some(&1));
    assert!(!parses.contains_key(&unrelated), "{parses:#?}");
}

#[test]
fn prerequisite_selection_returns_config_errors() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/rules/lint-rule-enforcement/fixture",
    );
    let files = [no_mistakes_invocation::RepoPath::resolve_os_path(
        &root,
        "src/clean.js",
    )];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    for (file, message) in [
        ("invalid-options.yml", "unknown"),
        ("invalid-selector.yml", "unclosed"),
    ] {
        let source = std::fs::read(no_mistakes_invocation::RepoPath::resolve_os_path(
            &root,
            &format!("configs/validation/{file}"),
        ))
        .unwrap();
        let config = serde_yaml::from_slice(&source).unwrap();
        let error = covered_files(&root, &config, &files, "no-var", None, &sources).unwrap_err();
        assert!(format!("{error:#}").contains(message), "{file}: {error:#}");
    }
}
