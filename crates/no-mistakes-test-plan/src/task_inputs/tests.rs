use super::TaskInputView;
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_rule_kernel::config::ci_checks::{NxTaskInputRef, TaskInputRef, TurboTaskInputRef};
use std::path::PathBuf;
use std::sync::Arc;

fn fixture_root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(name)
}

#[test]
fn turbo_task_input_cache_matches_global_local_and_package_extends() {
    let root = fixture_root("turbo-task-inputs");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let cache = TaskInputView::new(&root, &sources);

    let compiled = cache.compile(&[TaskInputRef {
        turbo: Some(TurboTaskInputRef {
            config: Some("turbo.json".to_string()),
            task: "lint".to_string(),
            package: Some("alpha".to_string()),
            project_root: Some("apps/alpha".to_string()),
            package_config: Some("apps/alpha/turbo.json".to_string()),
        }),
        nx: None,
    }]);
    assert!(compiled.warnings().is_empty(), "{:?}", compiled.warnings());
    assert!(compiled.matches("shared/global.env"));
    assert!(!compiled.matches("shared/ignored.env"));
    assert!(compiled.matches("shared/lint-policy.json"));
    assert!(compiled.matches("apps/alpha/extra-config.json"));
    assert!(compiled.matches("apps/alpha/assets/schema.txt"));
    assert!(!compiled.matches("apps/alpha/docs/guide.md"));
    assert!(!compiled.matches("unrelated/readme.txt"));
}

#[test]
fn turbo_task_input_cache_reports_missing_and_malformed_configs() {
    let root = fixture_root("turbo-task-inputs");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let cache = TaskInputView::new(&root, &sources);

    let compiled = cache.compile(&[
        TaskInputRef {
            turbo: Some(TurboTaskInputRef {
                config: Some("does-not-exist.json".to_string()),
                task: "lint".to_string(),
                package: None,
                project_root: None,
                package_config: None,
            }),
            nx: None,
        },
        TaskInputRef {
            turbo: Some(TurboTaskInputRef {
                config: Some("turbo-bad.json".to_string()),
                task: "lint".to_string(),
                package: None,
                project_root: None,
                package_config: None,
            }),
            nx: None,
        },
        TaskInputRef {
            turbo: Some(TurboTaskInputRef {
                config: Some("turbo-unknown-token.json".to_string()),
                task: "lint".to_string(),
                package: None,
                project_root: Some("apps/alpha".to_string()),
                package_config: None,
            }),
            nx: None,
        },
        TaskInputRef {
            turbo: Some(TurboTaskInputRef {
                config: Some("turbo.json".to_string()),
                task: "missing-task".to_string(),
                package: Some("alpha".to_string()),
                project_root: Some("apps/alpha".to_string()),
                package_config: Some("does-not-exist.json".to_string()),
            }),
            nx: None,
        },
    ]);
    assert!(compiled.warnings().len() >= 4, "{:?}", compiled.warnings());
}

#[test]
fn nx_task_input_cache_matches_named_inputs_defaults_and_reports_unanalyzable() {
    let root = fixture_root("nx-task-inputs");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let cache = TaskInputView::new(&root, &sources);

    let beta = cache.compile(&[TaskInputRef {
        turbo: None,
        nx: Some(NxTaskInputRef {
            config: Some("nx.json".to_string()),
            project: Some("apps/beta/project.json".to_string()),
            target: "test".to_string(),
            project_root: None,
        }),
    }]);
    assert!(beta.warnings().is_empty(), "{:?}", beta.warnings());
    assert!(beta.matches("shared/global-nx.json"));
    assert!(beta.matches("shared/test-defaults.json"));
    assert!(beta.matches("apps/beta/config.txt"));
    assert!(!beta.matches("apps/beta/README.md"));
    assert!(!beta.matches("unrelated/other.txt"));

    let edge = cache.compile(&[
        TaskInputRef {
            turbo: None,
            nx: Some(NxTaskInputRef {
                config: Some("nx-edge.json".to_string()),
                project: Some("apps/alpha/project.json".to_string()),
                target: "edge".to_string(),
                project_root: None,
            }),
        },
        TaskInputRef {
            turbo: None,
            nx: Some(NxTaskInputRef {
                config: Some("nx.json".to_string()),
                project: Some("apps/beta/project.json".to_string()),
                target: "missing".to_string(),
                project_root: None,
            }),
        },
        TaskInputRef {
            turbo: None,
            nx: Some(NxTaskInputRef {
                config: Some("missing-nx.json".to_string()),
                project: None,
                target: "test".to_string(),
                project_root: None,
            }),
        },
    ]);
    assert!(edge.matches("apps/alpha/assets/banner.txt"));
    assert!(edge.warnings().len() >= 4, "{:?}", edge.warnings());
}

#[test]
fn nx_non_array_target_inputs_warn_and_do_not_fall_back() {
    let root = fixture_root("nx-task-inputs");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let cache = TaskInputView::new(&root, &sources);

    let bad_project = cache.compile(&[TaskInputRef {
        turbo: None,
        nx: Some(NxTaskInputRef {
            config: Some("nx.json".to_string()),
            project: Some("apps/alpha/project-invalid-inputs.json".to_string()),
            target: "test".to_string(),
            project_root: None,
        }),
    }]);
    assert!(!bad_project.matches("apps/alpha/assets/banner.txt"));
    assert!(!bad_project.matches("shared/test-defaults.json"));
    assert_eq!(
        bad_project.warnings().len(),
        1,
        "{:?}",
        bad_project.warnings()
    );
    assert_eq!(bad_project.warnings()[0].r#type, "task-input-unanalyzable");
    assert_eq!(
        bad_project.warnings()[0].file,
        "apps/alpha/project-invalid-inputs.json"
    );
    assert!(
        bad_project.warnings()[0]
            .message
            .contains("expected array for `targets.test.inputs`"),
        "{:?}",
        bad_project.warnings()
    );

    let bad_default = cache.compile(&[TaskInputRef {
        turbo: None,
        nx: Some(NxTaskInputRef {
            config: Some("nx-invalid-inputs.json".to_string()),
            project: None,
            target: "bad-default".to_string(),
            project_root: Some("apps/alpha".to_string()),
        }),
    }]);
    assert!(!bad_default.matches("apps/alpha/assets/banner.txt"));
    assert_eq!(
        bad_default.warnings().len(),
        1,
        "{:?}",
        bad_default.warnings()
    );
    assert_eq!(bad_default.warnings()[0].r#type, "task-input-unanalyzable");
    assert_eq!(bad_default.warnings()[0].file, "nx-invalid-inputs.json");
    assert!(
        bad_default.warnings()[0]
            .message
            .contains("expected array for `targetDefaults.bad-default.inputs`"),
        "{:?}",
        bad_default.warnings()
    );
}

#[test]
fn single_star_task_globs_stay_within_one_path_segment_for_turbo_and_nx() {
    let turbo_root = fixture_root("turbo-task-inputs");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let turbo_view = TaskInputView::new(&turbo_root, &sources);

    let turbo_exclude = turbo_view.compile(&[TaskInputRef {
        turbo: Some(TurboTaskInputRef {
            config: Some("turbo.json".to_string()),
            task: "docs-exclude-root-md".to_string(),
            package: Some("alpha".to_string()),
            project_root: Some("apps/alpha".to_string()),
            package_config: None,
        }),
        nx: None,
    }]);
    assert!(
        turbo_exclude.warnings().is_empty(),
        "{:?}",
        turbo_exclude.warnings()
    );
    assert!(!turbo_exclude.matches("apps/alpha/README.md"));
    assert!(turbo_exclude.matches("apps/alpha/docs/guide.md"));

    let turbo_include = turbo_view.compile(&[TaskInputRef {
        turbo: Some(TurboTaskInputRef {
            config: Some("turbo.json".to_string()),
            task: "docs-only-root-md".to_string(),
            package: Some("alpha".to_string()),
            project_root: Some("apps/alpha".to_string()),
            package_config: None,
        }),
        nx: None,
    }]);
    assert!(
        turbo_include.warnings().is_empty(),
        "{:?}",
        turbo_include.warnings()
    );
    assert!(turbo_include.matches("apps/alpha/README.md"));
    assert!(!turbo_include.matches("apps/alpha/docs/guide.md"));

    let nx_root = fixture_root("nx-task-inputs");
    let nx_view = TaskInputView::new(&nx_root, &sources);

    let nx_exclude = nx_view.compile(&[TaskInputRef {
        turbo: None,
        nx: Some(NxTaskInputRef {
            config: Some("nx.json".to_string()),
            project: Some("apps/alpha/project.json".to_string()),
            target: "docs-exclude-root-md".to_string(),
            project_root: None,
        }),
    }]);
    assert!(
        nx_exclude.warnings().is_empty(),
        "{:?}",
        nx_exclude.warnings()
    );
    assert!(!nx_exclude.matches("apps/alpha/README.md"));
    assert!(nx_exclude.matches("apps/alpha/docs/page.md"));

    let nx_include = nx_view.compile(&[TaskInputRef {
        turbo: None,
        nx: Some(NxTaskInputRef {
            config: Some("nx.json".to_string()),
            project: Some("apps/alpha/project.json".to_string()),
            target: "docs-only-root-md".to_string(),
            project_root: None,
        }),
    }]);
    assert!(
        nx_include.warnings().is_empty(),
        "{:?}",
        nx_include.warnings()
    );
    assert!(nx_include.matches("apps/alpha/README.md"));
    assert!(!nx_include.matches("apps/alpha/docs/page.md"));
}

#[test]
fn independent_task_input_views_share_parses_only_within_the_request() {
    for (fixture, file) in [
        ("turbo-task-inputs", "turbo.json"),
        ("nx-task-inputs", "nx.json"),
    ] {
        let root = fixture_root(fixture);
        let load = |sources: &SourceStore| {
            TaskInputView::new(&root, sources)
                .load_json_object(file)
                .unwrap()
        };
        let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
        let first = load(&sources);
        assert!(Arc::ptr_eq(&first, &load(&sources)));
        let next = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
        assert!(!Arc::ptr_eq(&first, &load(&next)));
    }
}

#[test]
fn turbo_globstars_sharing_a_segment_are_rewritten_like_turbo() {
    use super::syntax::turbo_spelling;
    for (pattern, rewritten) in [
        ("src/**.ts", "src/**/*.ts"),
        ("src**", "src*/**"),
        ("src/**/**/a.ts", "src/**/a.ts"),
        ("src/**", "src/**"),
    ] {
        assert_eq!(turbo_spelling(pattern), rewritten);
    }
}

#[test]
fn nx_extended_groups_become_alternations() {
    use super::syntax::nx_spellings;
    for (pattern, spelling) in [
        (
            "**/?(*.)+(spec|test).[jt]s?(x)?(.snap)",
            "**/{,*.}{spec,test}.[jt]s{,x}{,.snap}",
        ),
        ("@(a|b)/c?.ts", "{a,b}/c?.ts"),
        ("@scope/a+b/x.ts", "@scope/a+b/x.ts"),
        ("src/(one)/**", "src/{one,(one)}/**"),
        (r"src/\(one\)/a.ts", r"src/\(one\)/a.ts"),
        ("[](]/[..]/x", "[](]/[..]/x"),
        ("{a,b}.ts", "{a,b}.ts"),
        ("[", "["),
    ] {
        assert_eq!(
            nx_spellings(pattern, false).unwrap(),
            [spelling],
            "{pattern}"
        );
    }
    assert_eq!(nx_spellings("(a|b)", true).unwrap(), ["{a,b}"]);
    for unreadable in [
        "!(a).ts",
        "*(a).ts",
        "{1..3}.ts",
        "[[:alpha:]].ts",
        "@(a|(b)).ts",
        "?(a.ts",
    ] {
        assert!(nx_spellings(unreadable, false).is_err(), "{unreadable}");
    }
}

#[test]
fn an_unreadable_inclusion_widens_and_an_unreadable_exclusion_is_dropped() {
    use super::compile::compile_file_set;
    use super::patterns::{TaskGlob, Tool};
    let turbo = |negated, base, pattern| TaskGlob::new(Tool::Turbo, negated, base, pattern);
    let mut warnings = Vec::new();
    let set = compile_file_set(
        Tool::Turbo,
        &[
            turbo(false, "apps/web", "src/a["),
            turbo(false, "", "{open"),
            turbo(true, "apps/web", "src/b["),
        ],
        None,
        "turbo.json",
        &mut warnings,
    );
    assert!(set.matches("apps/web/src/b.ts"));
    assert!(set.matches("anywhere.ts"));
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    assert!(warnings[0]
        .message
        .contains("selecting everything under `apps/web/src`"));
    assert!(warnings[1].message.contains("selecting every file"));
    assert!(warnings[2].message.contains("ignoring the exclusion"));
}

#[test]
fn blank_and_padded_entries_never_widen_an_exclusion() {
    use super::patterns::split_entry;
    let mut warnings = Vec::new();
    let mut split = |entry| split_entry(entry, "turbo.json", &mut warnings);
    assert_eq!(split("src/a.ts"), Some((false, "src/a.ts")));
    assert_eq!(split("!src/a.ts"), Some((true, "src/a.ts")));
    assert_eq!(split(" src/a.ts "), Some((false, "src/a.ts")));
    for dropped in ["", "!", "  ", "! src/a.ts", "!src/a.ts "] {
        assert_eq!(split(dropped), None, "{dropped:?}");
    }
    assert_eq!(warnings.len(), 6, "{warnings:?}");
}

#[test]
fn only_an_unescaped_wildcard_makes_a_pattern() {
    use super::patterns::{is_literal, Tool};
    for (pattern, turbo, nx) in [
        ("src/a.ts", true, true),
        (r"src/a\*b", true, true),
        ("src/*.ts", false, false),
        ("src/(one)", true, false),
        ("src/@(a|b)", true, false),
        ("src/+(a|b)", true, false),
    ] {
        assert_eq!(is_literal(Tool::Turbo, pattern), turbo, "{pattern}");
        assert_eq!(is_literal(Tool::Nx, pattern), nx, "{pattern}");
    }
}

#[test]
fn nx_warnings_are_given_once_per_task_input() {
    let root = fixture_root("nx-dependency-inputs");
    let inventory = FileInventory::from_paths(&[
        root.join("pnpm-workspace.yaml"),
        root.join("package.json"),
        root.join("apps/web/package.json"),
        root.join("libs/ui/package.json"),
        root.join("libs/core/package.json"),
        root.join("libs/tokens/project.json"),
    ]);
    let sources = SourceStore::new(Arc::new(inventory));
    let view = TaskInputView::new(&root, &sources);
    let input = TaskInputRef {
        turbo: None,
        nx: Some(NxTaskInputRef {
            config: None,
            project: Some("apps/web/project.json".to_string()),
            target: "caret-env".to_string(),
            project_root: None,
        }),
    };
    let env = |refs: &[TaskInputRef]| {
        let compiled = view.compile(refs);
        let warnings = compiled.warnings().iter();
        warnings.filter(|w| w.message.contains("(env)")).count()
    };
    assert_eq!(env(std::slice::from_ref(&input)), 1);
    assert_eq!(env(&[input.clone(), input]), 2);
}
