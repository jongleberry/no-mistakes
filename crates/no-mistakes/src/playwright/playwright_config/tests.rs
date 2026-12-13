mod load;
mod parse;
mod parse_more;

#[test]
fn graph_resolves_mixed_projects_once_from_the_visible_inventory() {
    use super::{load_selected, GraphProjects};
    use crate::codebase::ts_resolver::{normalize_path, TsConfig, VisiblePathLookup};
    use crate::codebase::ts_source::VisiblePathSnapshot;
    use std::path::Path;

    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-mixed-projects/fixture"),
    );
    let snapshot = VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));
    let mut visible = Vec::new();
    graph.visit_visible(&mut |path| visible.push(path.to_owned()));
    assert_eq!(visible.len(), graph.visible_len());
    assert_eq!(visible, graph.visible_cache_key());
    assert!(graph.contains_visible(&root.join("projects.ts")));
    assert!(!graph.contains_visible(&root.join("missing.ts")));

    let config = load_selected(
        &root,
        &["playwright.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();
    let projects = config.projects;
    assert_eq!(projects.len(), 5);
    assert_eq!(projects[0].name.as_deref(), Some("local"));
    assert_eq!(
        projects[0].base_url.as_deref(),
        Some("https://local.invalid")
    );
    assert_eq!(projects[0].test_id_attribute.as_deref(), Some("data-local"));
    assert_eq!(projects[1].name.as_deref(), Some("imported"));
    assert_eq!(
        projects[1].base_url.as_deref(),
        Some("https://mixed.invalid")
    );
    assert_eq!(projects[1].test_id_attribute.as_deref(), Some("data-key"));
    for project in &projects[2..4] {
        assert_eq!(project.base_url.as_deref(), Some("https://root.invalid"));
        assert_eq!(project.test_id_attribute.as_deref(), Some("data-root"));
    }
    assert_eq!(
        projects[4].base_url.as_deref(),
        Some("https://unused.invalid")
    );
    assert_eq!(
        projects[4].test_id_attribute.as_deref(),
        Some("data-unused")
    );
}

#[test]
fn selected_graph_keeps_distinct_regexes_and_skips_other_project_resolution() {
    use super::{load_selected, GraphProjects};
    use crate::codebase::ts_resolver::{normalize_path, TsConfig};
    use crate::codebase::ts_source::VisiblePathSnapshot;
    use std::path::Path;

    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-mixed-projects/fixture"),
    );
    let snapshot = VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));
    let paths = ["web.config.ts".into(), "mobile.config.ts".into()];
    let load = |name| {
        load_selected(
            &root,
            &paths,
            Some(name),
            Some(&graph.sources),
            Some(&graph),
        )
    };
    let web = load("web").unwrap();
    assert_eq!(web.projects.len(), 2);
    for (project, file) in web.projects.iter().zip(["first.spec.ts", "second.spec.ts"]) {
        assert!(project.pattern_options.test_match.regexes[0].is_match(file));
    }
    assert!(load("mobile")
        .err()
        .unwrap()
        .to_string()
        .contains("testDir"));
}

#[test]
fn graph_distinguishes_empty_spreads_from_partial_imports() {
    use super::{load_selected, GraphProjects};
    use crate::codebase::ts_resolver::{normalize_path, TsConfig};
    use crate::codebase::ts_source::VisiblePathSnapshot;
    use std::path::Path;
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-mixed-projects/fixture"),
    );
    let tsconfig = TsConfig::default();
    let snapshot = VisiblePathSnapshot::new(&root);
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));
    let load = |file: &str| {
        load_selected(
            &root,
            &[file.into()],
            None,
            Some(&graph.sources),
            Some(&graph),
        )
    };
    assert!(load("override.config.ts")
        .err()
        .unwrap()
        .is::<super::UnresolvedProjects>());
    let issues = Default::default();
    let mut partial = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));
    partial.unresolved = Some(&issues);
    let config = load_selected(
        &root,
        &["obscured-sibling.config.ts".into()],
        None,
        Some(&partial.sources),
        Some(&partial),
    )
    .unwrap();
    assert_eq!(config.projects.len(), 1);
    assert_eq!(config.projects[0].test_dir, "desktop");
    assert_eq!(issues.lock().unwrap().len(), 1);
    for file in [
        "spread-profile.config.ts",
        "unrelated-profile.config.ts",
        "alias-profile.config.ts",
        "public-local.config.ts",
        "public-forward.config.ts",
        "public-import.config.ts",
        "layered-profile.config.ts",
    ] {
        let profile = load(file).unwrap();
        assert_eq!(profile.projects[0].test_dir, "restored");
        assert_eq!(profile.projects[0].test_ignore, ["**/current/**"]);
    }
    let restored = load("restored-matchers.config.ts").unwrap();
    assert!(restored.matcher_warnings(&root).is_empty());
    assert_eq!(restored.projects[0].test_match, ["**/*.pw.ts"]);
    let explicit = load("imported-filters-explicit.config.ts").unwrap();
    assert_eq!(explicit.projects[0].test_dir, "browser");
    assert!(explicit.projects[0].test_match.is_empty());
    assert!(explicit.matcher_warnings(&root).is_empty());
    let filtered = load("imported-filters.config.ts").unwrap();
    assert_eq!(filtered.projects[0].test_dir, "desktop");
    assert!(filtered.projects[0].test_match.is_empty());
    assert_eq!(filtered.projects[0].test_ignore, ["**/skip/**"]);
    assert!(filtered.matcher_warnings(&root).is_empty());
    assert!(!load("opaque-filters.config.ts")
        .unwrap()
        .matcher_warnings(&root)
        .is_empty());
    let recovered = load("imported-directory.config.ts").unwrap();
    let dirs: Vec<_> = recovered
        .projects
        .iter()
        .map(|p| p.test_dir.as_str())
        .collect();
    assert_eq!(dirs, ["desktop", "browser"]);
    let overridden = load("getter-override.config.ts").unwrap();
    assert_eq!(overridden.projects.len(), 1);
    assert!(load("opaque.config.ts")
        .err()
        .unwrap()
        .is::<super::UnresolvedProjects>());
    for (file, directory) in [
        ("empty-override.config.ts", "default"),
        ("deadline-only.config.ts", "desktop"),
        ("deadline-root.config.ts", "desktop"),
        ("visible-star.config.ts", "desktop"),
        ("visible-star-root.config.ts", "desktop"),
        ("restored-member.config.ts", "restored"),
        ("imported-restored.config.ts", "restored"),
        ("spread-profile.config.ts", "restored"),
        ("namespace-profile.config.ts", "namespace"),
        ("logical-workers.config.ts", "browser"),
        ("conditional-bracket.config.ts", "browser"),
        ("bound-wrapper.config.ts", "desktop"),
        ("namespace-wrapper.config.ts", "desktop"),
        ("logical-reporter.config.ts", "browser"),
        ("logical-comparison.config.ts", "browser"),
        ("logical-absent.config.ts", "browser"),
        ("logical-disabled.config.ts", "browser"),
        ("unused-directory.config.ts", "desktop"),
        ("imported-retries.config.ts", "."),
        ("nested-retries.config.ts", "desktop"),
        ("conditional.config.ts", "browser"),
        ("conditional-options.config.ts", "."),
        ("type-only.config.ts", "desktop"),
        ("initializer-copy.config.ts", "browser"),
        ("initializer-shadow.config.ts", "browser"),
        ("initializer-stored.config.ts", "browser"),
        ("initializer-unrelated.config.ts", "browser"),
        ("initializer-local-accessor.config.ts", "browser"),
        ("initializer-local-method.config.ts", "browser"),
        ("initializer-index.config.ts", "browser"),
        ("initializer-read.config.ts", "browser"),
        ("computed-restored.config.ts", "desktop"),
        ("computed-unrelated.config.ts", "browser"),
    ] {
        let config = load(file).unwrap();
        assert_eq!(config.projects.len(), 1, "{file}");
        assert_eq!(config.projects[0].test_dir, directory, "{file}");
    }
    for file in [
        "conditional-opaque.config.ts",
        "opaque-member.config.ts",
        "null-profile.config.ts",
        "getter-profile.config.ts",
        "hidden-profile.config.ts",
        "imported-member.config.ts",
        "conditional-list.config.ts",
        "conditional-directory.config.ts",
        "computed-spread.config.ts",
        "computed-direct.config.ts",
        "computed-method.config.ts",
        "mutated.config.ts",
        "initializer-spread-call.config.ts",
        "initializer-local-getter.config.ts",
        "initializer-pattern-object.config.ts",
        "initializer-pattern-plain.config.ts",
        "initializer-sparse.config.ts",
        "initializer-key-write.config.ts",
        "initializer-method-write.config.ts",
        "initializer-uninitialized.config.ts",
        "initializer-pattern-rest.config.ts",
        "initializer-pattern-nested.config.ts",
        "initializer-pattern-default.config.ts",
        "initializer-pattern-computed.config.ts",
        "initializer-pattern-array.config.ts",
        "initializer-pattern-array-default.config.ts",
        "initializer-getter.config.ts",
        "initializer-index-getter.config.ts",
        "initializer-index-shift.config.ts",
        "initializer-outer-alias.config.ts",
        "initializer-outer-array.config.ts",
        "initializer-outer-object.config.ts",
        "initializer-direct-key.config.ts",
        "initializer-direct-index.config.ts",
        "initializer-member-cycle.config.ts",
        "initializer-member-missing.config.ts",
        "initializer-member-computed.config.ts",
        "initializer-member-accessor.config.ts",
        "initializer-member-dynamic.config.ts",
        "initializer-alias.config.js",
        "initializer-import.config.ts",
        "initializer-iterator.config.ts",
        "initializer-opaque.config.ts",
        "initializer-write.config.ts",
        "config-branch.config.ts",
        "config-mutation.config.ts",
        "logical-projects.config.ts",
        "logical-directory.config.ts",
        "logical-opaque.config.ts",
        "logical-mutation.config.ts",
        "written-directory.config.ts",
        "written-profile-member.config.ts",
        "written-import.config.ts",
        "written-workers.config.ts",
        "written-timeout.config.ts",
        "deadline-first.config.ts",
        "deadline-last.config.ts",
        "shadow-star-project.config.ts",
        "shadow-star-root.config.ts",
        "written-timeout-array.config.ts",
        "written-namespace-array.config.ts",
        "written-namespace.config.ts",
        "written-namespace-alias.config.ts",
        "written-alias.config.ts",
        "written-default.config.ts",
        "unknown-directory.config.ts",
        "unknown-empty.config.ts",
        "unknown-project-directory.config.ts",
        "bound-factory.config.ts",
        "bound-parameter.config.ts",
        "direct-wrapper.config.ts",
        "shadow-wrapper.config.ts",
        "bound-satisfies.config.ts",
        "logical-reporter-call.config.ts",
        "conditional-guard.config.ts",
        "conditional-value.config.ts",
        "branch.config.ts",
    ] {
        assert!(load(file)
            .err()
            .expect(file)
            .is::<super::UnresolvedProjects>());
    }
    assert_eq!(
        load("initializer-empty.config.ts").unwrap().projects.len(),
        1
    );
    let empty = load("empty.config.ts").unwrap();
    assert_eq!(empty.projects.len(), 1);
    assert!(load("spread.config.ts")
        .err()
        .unwrap()
        .is::<super::UnresolvedProjects>());
    let error = load("partial.config.ts")
        .err()
        .expect("unknown imported spread");
    assert!(error.is::<super::UnresolvedProjects>());
}

use super::{load_selected, GraphProjects};
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::VisiblePathSnapshot;
use std::path::Path;

#[test]
fn playwright_inline_root_spread_recovers_project_directory() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-mixed-projects/fixture"),
    );
    let snapshot = VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));
    let config = load_selected(
        &root,
        &["inline-root.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();
    assert_eq!(config.projects[0].test_dir, "desktop");
    assert_eq!(
        config.projects[0].test_id_attribute.as_deref(),
        Some("data-pw")
    );
}

#[test]
fn playwright_inherited_getter_rejects_graph_scope() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-mixed-projects/fixture"),
    );
    let snapshot = VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));
    let error = load_selected(
        &root,
        &["inherited-getter.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .err()
    .expect("unsupported inherited directory");
    assert!(error.to_string().contains("accessor for testDir"));
}

#[test]
fn playwright_effective_directories_ignore_stale_and_unselected_options() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-mixed-projects/fixture"),
    );
    let snapshot = VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));
    for file in [
        "ordered-root.config.ts",
        "ordered-project.config.ts",
        "template-directory.config.ts",
        "template-override.config.ts",
    ] {
        for resolver in [None, Some(&graph)] {
            let parsed =
                load_selected(&root, &[file.into()], None, Some(&graph.sources), resolver).unwrap();
            assert_eq!(parsed.projects[0].test_dir, "desktop");
        }
    }
    let selected = load_selected(
        &root,
        &["inherited-getter.config.ts".into(), "web.config.ts".into()],
        Some("web"),
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();
    assert_eq!(selected.projects.len(), 2);
}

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
            assert!(error.is::<super::UnresolvedProjects>(), "{file}: {error}");
        }
        let (config, failures) = super::load_partial_with_sources(&root, &path, &sources).unwrap();
        assert!(config.name.is_none(), "{file}");
        if failures.is_empty() {
            let loaded = [(path.clone(), config)];
            assert!(
                super::select_loaded(&root, &paths[..1], Some("web"), &loaded)
                    .err()
                    .expect(file)
                    .is::<super::UnresolvedProjects>()
            );
        } else {
            assert!(failures[0].1.is::<super::UnresolvedProjects>(), "{file}");
        }
        assert_eq!(super::config_name_with_sources(&path, &sources), None);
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
            super::load_partial_with_sources(&root, &paths[0], &sources).unwrap();
        assert!(errors.is_empty(), "{file}");
        assert_eq!(partial.projects.len(), 2);
        let loaded = super::load_configs_with_sources(&root, &paths, Some(&sources)).unwrap();
        assert_eq!(
            super::select_loaded(&root, &paths, None, &loaded)
                .unwrap()
                .projects
                .len(),
            2
        );
        for result in [
            super::select_loaded(&root, &paths, Some("web"), &loaded),
            super::load_many(&root, &paths, Some("web")),
            load_selected(&root, &paths, Some("web"), Some(&sources), Some(&graph)),
        ] {
            assert!(result.err().expect(file).is::<super::UnresolvedProjects>());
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
        super::load_many(&root, &[duplicate], None)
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
        let selected = super::load_many(&root, &paths, Some("web")).unwrap();
        assert_eq!(selected.projects.len(), 1);
        assert_eq!(
            super::config_name_with_sources(&known, &sources).as_deref(),
            Some("mobile")
        );
    }
}
