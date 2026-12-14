use crate::playwright::playwright_config::load::{
    load, load_many, load_with_sources, select_loaded,
};
use crate::playwright::playwright_config::types::TestProject;
use crate::playwright::test_support::fixture_path;
use std::path::{Path, PathBuf};

#[test]
fn load_without_config_uses_default_project() {
    let parsed = load_many(Path::new("/repo"), &[], None).unwrap();
    assert_eq!(parsed.projects[0].test_dir, ".");
    assert!(parsed.projects[0]
        .test_match
        .contains(&"**/*.spec.ts".to_string()));
}

#[test]
fn load_many_without_configs_rejects_project_filter() {
    let err = load_many(Path::new("/repo"), &[], Some("storybook"))
        .err()
        .expect("expected project filter without config to fail");
    assert!(err.to_string().contains("--project requires"));
}

#[test]
fn load_missing_config_errors() {
    let err = load(Path::new("/repo"), Path::new("/repo/missing.ts"))
        .err()
        .expect("expected missing config to fail");
    assert!(err.to_string().contains("does not exist"));
}

#[test]
fn load_many_errors_when_project_filter_matches_no_config() {
    let dir = fixture_path(&["scan-config", "multi-playwright-config"]);
    let config = dir.join("playwright.config.mts");
    let err = load_many(&dir, &[config], Some("missing"))
        .err()
        .expect("expected missing config name to fail");
    assert!(err.to_string().contains("no Playwright config found"));
}

#[test]
fn load_many_errors_when_config_is_missing_name_for_filter() {
    let dir = fixture_path(&["ast-snippets", "playwright_config", "load-existing"]);
    let config = dir.join("playwright.config.ts");
    let err = load_many(&dir, &[config], Some("project"))
        .err()
        .expect("expected missing name to fail");
    assert!(err.to_string().contains("must define top-level name"));
}

#[test]
fn validate_config_names_errors_on_duplicate_names() {
    let dir = fixture_path(&["scan-config", "multi-playwright-config"]);
    let config = dir.join("playwright.config.mts");
    // Loading the same config twice should error with "duplicated" since both have same name
    let err = load_many(&dir, &[config.clone(), config], None)
        .err()
        .expect("expected duplicate config name to fail");
    assert!(err.to_string().contains("duplicated"));
}

#[test]
fn load_many_without_project_filter_combines_configs() {
    let dir = fixture_path(&["scan-config", "multi-playwright-config"]);
    let config = dir.join("playwright.config.mts");
    let storybook = dir.join("playwright.storybook.config.mts");

    // Using `None` as the filter should combine all projects and clear the top-level name
    let result = load_many(&dir, &[config, storybook], None).unwrap();
    assert_eq!(result.name, None);
    assert_eq!(result.projects.len(), 2);
}

#[test]
fn load_many_with_single_config_without_filter_succeeds() {
    let dir = fixture_path(&["scan-config", "multi-playwright-config"]);
    let config = dir.join("playwright.config.mts");

    let result = load_many(&dir, &[config], None).unwrap();
    assert_eq!(result.name, None);
    assert_eq!(result.projects.len(), 1);
}

#[test]
fn select_loaded_rejects_an_omitted_relative_config() {
    let dir = fixture_path(&["ast-snippets", "playwright_config", "load-existing"]);
    let relative = PathBuf::from("playwright.config.ts");

    let error = select_loaded(&dir, std::slice::from_ref(&relative), None, &[])
        .err()
        .expect("a requested config must have a corresponding prepared value");

    assert_eq!(
        error.to_string(),
        "Playwright config was not prepared: playwright.config.ts"
    );
}

#[test]
fn load_many_with_matching_project_filter_selects_named_config() {
    let dir = fixture_path(&["scan-config", "multi-playwright-config"]);
    let config = dir.join("playwright.config.mts");
    let storybook = dir.join("playwright.storybook.config.mts");
    // config_name_filter=Some("web") exercises the is_some_and closure on line 53
    let result = load_many(&dir, &[config, storybook], Some("web")).unwrap();
    assert_eq!(result.name.as_deref(), Some("web"));
    assert!(!result.projects.is_empty());
}

#[test]
fn load_many_with_single_unnamed_config_selects_inner_project() {
    let dir = fixture_path(&["integration-tests", "basic"]);
    let config = dir.join("playwright.config.ts");

    let result = load_many(&dir, &[config], Some("pw-unit")).unwrap();

    assert_eq!(result.name, None);
    assert_eq!(result.projects.len(), 1);
    assert_eq!(result.projects[0].name.as_deref(), Some("pw-unit"));
}

#[test]
fn load_existing_config_reads_and_parses() {
    let dir = fixture_path(&["ast-snippets", "playwright_config", "load-existing"]);
    let config = dir.join("playwright.config.ts");
    let parsed = load(&dir, &config).unwrap();
    assert_eq!(parsed.projects[0].test_dir, "./tests");
}

#[test]
fn load_directory_config_path_returns_read_error() {
    let dir = fixture_path(&["ast-snippets", "playwright_config", "load-existing"]);
    let err = load(&dir, &dir)
        .err()
        .expect("expected directory config path to fail");
    assert!(!err.to_string().is_empty());
}

#[test]
fn load_surfaces_config_parse_errors() {
    let dir = fixture_path(&["ast-snippets", "playwright_config", "load-invalid"]);
    let config = dir.join("playwright.config.ts");

    let err = load(&dir, &config).err().unwrap();

    assert!(format!("{err:#}").contains("playwright.config.ts"));

    let err = load_many(&dir, &[config], None).err().unwrap();
    assert!(format!("{err:#}").contains("playwright.config.ts"));
}

#[test]
fn test_dir_resolves_absolute_relative_and_relative_config_dir() {
    let absolute = TestProject {
        name: None,
        config_dir: PathBuf::from("/repo"),
        test_dir: "/tmp/tests".to_string(),
        test_match: vec![],
        test_ignore: vec![],
        uncertain_config_line: None,
        uncertain_config_name: None,
        pattern_options: Default::default(),
        base_url: None,
        test_id_attribute: Some("data-testid".to_string()),
    };
    assert_eq!(
        absolute.test_dir(Path::new("/repo")),
        PathBuf::from("/tmp/tests")
    );

    let absolute_config_relative_test_dir = TestProject {
        name: None,
        config_dir: PathBuf::from("/repo"),
        test_dir: "tests".to_string(),
        test_match: vec![],
        test_ignore: vec![],
        uncertain_config_line: None,
        uncertain_config_name: None,
        pattern_options: Default::default(),
        base_url: None,
        test_id_attribute: Some("data-testid".to_string()),
    };
    assert_eq!(
        absolute_config_relative_test_dir.test_dir(Path::new("/repo")),
        PathBuf::from("/repo/tests")
    );

    let relative_config = TestProject {
        name: None,
        config_dir: PathBuf::from("config"),
        test_dir: "tests".to_string(),
        test_match: vec![],
        test_ignore: vec![],
        uncertain_config_line: None,
        uncertain_config_name: None,
        pattern_options: Default::default(),
        base_url: None,
        test_id_attribute: Some("data-testid".to_string()),
    };
    assert_eq!(
        relative_config.test_dir(Path::new("/repo")),
        PathBuf::from("/repo/config/tests")
    );
}

#[test]
fn load_bare_config_path_uses_root() {
    // Exercises the bare-path resolution branch in `load` (lines 12-17):
    // passing just a filename (no parent component) should resolve against
    // `root` so the file is found and the parent is set correctly.
    let dir = fixture_path(&["ast-snippets", "playwright_config", "bare-config-path"]);
    let bare = Path::new("playwright.config.ts");
    let parsed = load(&dir, bare).unwrap();
    assert_eq!(parsed.projects[0].test_dir, "tests");
}

#[test]
fn load_with_sources_reuses_the_prepared_store() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let dir = fixture_path(&["ast-snippets", "playwright_config", "load-existing"]);
    let config = dir.join("playwright.config.ts");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&config)));
    let store = SourceStore::new(inventory);

    let parsed = load_with_sources(&dir, &config, Some(&store)).unwrap();
    let reads = store.physical_read_count();
    assert_eq!(parsed.projects[0].test_dir, "./tests");
    assert!(reads >= 1);

    load_with_sources(&dir, &config, Some(&store)).unwrap();
    assert_eq!(store.physical_read_count(), reads);
}

#[test]
fn playwright_config_load_source_does_not_read_the_filesystem_directly() {
    let source = include_str!("../load.rs");
    assert!(!source.contains("std::fs::read_to_string"));
    assert!(source.contains("read_prepared_or_open"));
}

#[test]
fn only_selected_configs_require_resolved_projects() {
    let dir = fixture_path(&["ast-snippets", "playwright_config"]);
    let paths = [dir.join("web.ts"), dir.join("mobile.ts")];
    let selected = load_many(&dir, &paths, Some("web")).unwrap();
    assert_eq!(selected.projects[0].test_dir, "./browser");
    let error = load_many(&dir, &paths, Some("mobile")).err().unwrap();
    assert!(error.is::<super::super::UnresolvedProjects>());
}

#[test]
fn project_writes_do_not_block_other_named_configs() {
    let dir = fixture_path(&["ast-snippets", "playwright_config"]);
    let configs = [dir.join("written-root.ts"), dir.join("reporter-push.ts")];
    let parsed = load_many(&dir, &configs, Some("healthy")).unwrap();
    assert_eq!(parsed.projects.len(), 1);
    assert_eq!(parsed.projects[0].test_dir, "browser");
    let error = load_many(&dir, &configs, Some("changed")).err().unwrap();
    assert!(error.is::<super::super::UnresolvedProjects>());
}

#[test]
fn rewritten_name_cannot_be_used_to_skip_a_config() {
    let dir = fixture_path(&["ast-snippets", "playwright_config"]);
    let configs = [dir.join("written-name.ts"), dir.join("reporter-push.ts")];
    let error = load_many(&dir, &configs, Some("healthy")).err().unwrap();
    assert!(error.is::<super::super::UnresolvedProjects>());
}
use super::super as config;
use super::{load_selected, GraphProjects, TsConfig, VisiblePathSnapshot};

#[test]
fn named_selection_needs_a_proven_config_identity() {
    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-mixed-projects",
    ]);
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, sources.clone());
    for file in [
        "local-wrapper.config.ts",
        "wrapped-dir.config.ts",
        "wrapped-child-dir.config.ts",
        "reassigned.config.cjs",
        "reassigned-ns.config.cjs",
        "patched-ns.config.cjs",
        "unnamed-collision.config.ts",
        "unbound-collision.config.ts",
        "rewrite.config.ts",
        "duplicate.config.ts",
        "missing.config.ts",
        "reexport.config.ts",
        "import-alias.config.ts",
    ] {
        let path = root.join(file);
        let paths = [path.clone(), root.join("healthy.config.ts")];
        for resolver in [None, Some(&graph)] {
            let error = load_selected(&root, &paths, Some("web"), Some(&sources), resolver)
                .err()
                .expect(file);
            assert!(error.is::<config::UnresolvedProjects>(), "{file}: {error}");
        }
        let (config, failures) = config::load_partial_with_sources(&root, &path, &sources).unwrap();
        assert!(config.name.is_none(), "{file}");
        if failures.is_empty() {
            let loaded = [(path.clone(), config)];
            assert!(
                config::select_loaded(&root, &paths[..1], Some("web"), &loaded)
                    .err()
                    .expect(file)
                    .is::<config::UnresolvedProjects>()
            );
        } else {
            assert!(failures[0].1.is::<config::UnresolvedProjects>(), "{file}");
        }
        assert_eq!(config::config_name_with_sources(&path, &sources), None);
    }
    for file in [
        "child-collision.config.ts",
        "child-collision.config.cjs",
        "unnamed-collision.config.ts",
        "unbound-collision.config.ts",
        "unnamed-collision.config.cjs",
    ] {
        let paths = [root.join(file)];
        let (partial, errors) =
            config::load_partial_with_sources(&root, &paths[0], &sources).unwrap();
        assert!(errors.is_empty(), "{file}");
        assert_eq!(partial.projects.len(), 2);
        let loaded = config::load_configs_with_sources(&root, &paths, Some(&sources)).unwrap();
        assert_eq!(
            config::select_loaded(&root, &paths, None, &loaded)
                .unwrap()
                .projects
                .len(),
            2
        );
        for result in [
            config::select_loaded(&root, &paths, Some("web"), &loaded),
            config::load_many(&root, &paths, Some("web")),
            load_selected(&root, &paths, Some("web"), Some(&sources), Some(&graph)),
        ] {
            assert!(result.err().expect(file).is::<config::UnresolvedProjects>());
        }
    }
    let duplicate = root.join("duplicate.config.ts");
    for resolver in [None, Some(&graph)] {
        let config = load_selected(
            &root,
            std::slice::from_ref(&duplicate),
            None,
            Some(&sources),
            resolver,
        )
        .unwrap();
        assert_eq!(config.projects[0].test_dir, "old");
    }
    assert_eq!(
        config::load_many(&root, &[duplicate], None)
            .unwrap()
            .projects[0]
            .test_dir,
        "old"
    );
    for file in [
        "known-namespace.config.ts",
        "known-require.config.cjs",
        "known.config.ts",
    ] {
        let known = root.join(file);
        let paths = [known.clone(), root.join("healthy.config.ts")];
        let selected = config::load_many(&root, &paths, Some("web")).unwrap();
        assert_eq!(selected.projects.len(), 1);
        assert_eq!(
            config::config_name_with_sources(&known, &sources).as_deref(),
            Some("mobile")
        );
    }
}

#[test]
fn generator_arguments_can_escape_through_yield() {
    let dir = fixture_path(&["codebase-analysis", "playwright-readonly-validators"]);
    for file in [
        "generator.ts",
        "expression.ts",
        "nested.ts",
        "replaced.ts",
        "fixture-alias.ts",
    ] {
        let error = load(&dir, &dir.join(file)).err().expect(file);
        assert!(
            error.to_string().contains("A call may mutate"),
            "{file}: {error}"
        );
    }
}

#[test]
fn helper_parameters_do_not_imply_a_config_merge() {
    let dir = fixture_path(&["codebase-analysis", "playwright-readonly-validators"]);
    let error = load(&dir, &dir.join("helper.ts"))
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("Keep helper parameters separate"), "{error}");
    assert!(!error.contains("Combine"), "{error}");
}

#[test]
fn generator_calls_preserve_nested_writes_and_callback_checks() {
    let dir = fixture_path(&["codebase-analysis", "playwright-readonly-validators"]);
    for file in ["reporter.ts", "unsafe-callback.ts"] {
        let error = load(&dir, &dir.join(file)).err().expect(file);
        assert!(
            error
                .to_string()
                .contains("cannot determine Playwright projects"),
            "{file}: {error}"
        );
    }
    for file in ["primitive.ts", "callback.ts"] {
        let config = load(&dir, &dir.join(file)).expect(file);
        assert_eq!(config.projects[0].test_dir, "browser", "{file}");
    }
}

#[test]
fn literal_projects_after_dynamic_properties_preserve_directory_diagnostics() {
    let root = fixture_path(&["check-runner", "playwright-selection"]);
    let snapshot = VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));
    for resolver in [None, Some(&graph)] {
        let load_config =
            |file: &str| load_selected(&root, &[file.into()], None, Some(&graph.sources), resolver);
        for file in ["spread.config.ts", "computed.config.ts"] {
            let config = load_config(file).unwrap();
            assert_eq!(config.projects.len(), 1);
            assert_eq!(config.projects[0].test_dir, "browser");
        }
        let error = load_config("mutated.config.ts").err().unwrap();
        assert!(error.to_string().contains("remove later writes"), "{error}");
    }
}

#[test]
fn rule_selection_follows_single_wrapped_factory_while_multi_config_keeps_wrapper_uncertainty() {
    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-readonly-validators",
    ]);
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let a = root.join("wrapped-named-a.config.mts");
    let b = root.join("wrapped-named-b.config.mts");
    let single = [a.clone()];
    let both = [a.clone(), b.clone()];
    let loaded = config::load_configs_with_sources(&root, &both, Some(&sources)).unwrap();

    let selected = config::select_loaded_for_rules(&root, &single, Some("web"), &loaded).unwrap();
    assert_eq!(selected.name.as_deref(), Some("web"));
    assert_eq!(selected.projects.len(), 1);
    assert_eq!(selected.projects[0].test_dir, "./tests");

    let child = config::select_loaded_for_rules(&root, &single, Some("chromium"), &loaded).unwrap();
    assert_eq!(child.projects.len(), 1);
    assert_eq!(child.projects[0].name.as_deref(), Some("chromium"));

    let unfiltered = config::select_loaded_for_rules(&root, &both, None, &loaded).unwrap();
    assert_eq!(unfiltered.projects.len(), 2);

    let multi_err = config::select_loaded_for_rules(&root, &both, Some("web"), &loaded)
        .err()
        .expect("multi-config named selection must keep wrapper uncertainty");
    assert!(multi_err.is::<config::UnresolvedProjects>());

    let cli_err = config::select_loaded(&root, &single, Some("web"), &loaded)
        .err()
        .expect("named CLI selection must keep wrapper uncertainty");
    assert!(cli_err.is::<config::UnresolvedProjects>());
}

#[test]
fn readonly_imported_and_local_validators_preserve_exported_projects() {
    let root = fixture_path(&["codebase-analysis", "playwright-readonly-validators"]);
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    for file in [
        "reexport.config.mts",
        "namespace.config.mts",
        "default-and-arrow.config.mts",
        "cjs-require.config.cjs",
        "local-destructured.config.mts",
        "local-copy-return.config.mts",
        "recursive-readonly.config.mts",
    ] {
        let path = root.join(file);
        let (parsed, failures) = config::load_partial_with_sources(&root, &path, &sources).unwrap();
        assert!(failures.is_empty(), "{file}: {failures:?}");
        assert_eq!(parsed.projects.len(), 1, "{file}");
        assert_eq!(parsed.projects[0].test_dir, "./tests", "{file}");
        let standalone = load(&root, &path).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!(standalone.projects[0].test_dir, "./tests", "{file}");
    }
}

#[test]
fn mutating_escaping_and_cyclic_validators_remain_unresolved() {
    let root = fixture_path(&["codebase-analysis", "playwright-readonly-validators"]);
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    for file in [
        "local-arguments.config.mts",
        "loop-mutation.config.mts",
        "leak-mutation.config.mts",
        "arguments-mutation.config.mts",
        "passthrough-mutation.config.mts",
        "nested-mutation.config.mts",
        "cycle.config.mts",
        "reassigned-let.config.mts",
        "reassigned-fn.config.mts",
        "multi-arg-return.config.mts",
        "local-copy-nested-mutation.config.mts",
        "fallback-loop-mutation.config.mts",
        "object-escape-mutation.config.mts",
        "boxed-escape-mutation.config.mts",
        "array-escape-mutation.config.mts",
        "box-write-mutation.config.mts",
        "recursive-return.config.mts",
        "mutual-recursive-return.config.mts",
        "default-param-omitted.config.mts",
        "default-param-undefined.config.mts",
    ] {
        let path = root.join(file);
        let (_, failures) = config::load_partial_with_sources(&root, &path, &sources).unwrap();
        assert_eq!(failures.len(), 1, "{file}");
        assert!(
            failures[0].1.is::<config::UnresolvedProjects>(),
            "{file}: {}",
            failures[0].1
        );
    }
}
