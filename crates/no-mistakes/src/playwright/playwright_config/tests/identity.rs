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
