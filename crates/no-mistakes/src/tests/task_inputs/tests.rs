use super::TaskInputView;
use crate::codebase::ts_source::{FileInventory, SourceStore};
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
    assert!(edge.warnings().len() >= 5, "{:?}", edge.warnings());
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
