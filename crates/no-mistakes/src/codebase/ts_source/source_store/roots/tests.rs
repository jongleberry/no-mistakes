use super::*;
use crate::codebase::ts_source::FileInventory;

#[test]
fn inferred_project_roots_reuse_inventory_and_keep_request_roots_distinct() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check/unused-allow-missing/fixture"),
    );
    let mut config =
        crate::config::v2::load_v2_config(&root, Some(&root.join("implicit-root.yml"))).unwrap();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[
        root.join("next.config.mjs"),
        root.join("vite.config.ts"),
    ])))
    .with_complete_inventory();
    for _ in 0..2 {
        assert_eq!(
            sources
                .inferred_roots_for_projects(&root, config.projects.values())
                .nextjs,
            Some(Some(root.clone()))
        );
    }
    assert_eq!(sources.inferred_roots.get().unwrap().slots.len(), 1);
    assert_eq!(
        sources
            .inferred_roots_for_projects(&root.join("src"), config.projects.values())
            .nextjs,
        Some(None)
    );
    assert_eq!(sources.inferred_roots.get().unwrap().slots.len(), 2);
    config.projects.get_mut("web").unwrap().root = Some("src".into());
    assert_eq!(
        sources
            .inferred_roots_for_projects(&root, config.projects.values())
            .nextjs,
        None
    );
    assert_eq!(sources.inferred_roots.get().unwrap().slots.len(), 2);
    assert_eq!(sources.physical_read_count(), 0);
    config.projects.get_mut("web").unwrap().root = None;
    config.projects.get_mut("web").unwrap().type_ = Some(ProjectType::Vitejs);
    assert_eq!(
        sources
            .inferred_roots_for_projects(&root, config.projects.values())
            .vitejs,
        Some(Some(root.clone()))
    );
    assert_eq!(sources.physical_read_count(), 1);
    config.projects.get_mut("web").unwrap().type_ = Some(ProjectType::Remix);
    assert_eq!(
        sources
            .inferred_roots_for_projects(&root, config.projects.values())
            .remix,
        Some(None)
    );
    assert_eq!(sources.physical_read_count(), 1);
    let direct = SourceStore::new(Arc::new(FileInventory::from_paths(&[
        root.join("remix.config.js")
    ])));
    assert_eq!(
        direct
            .inferred_roots_for_projects(&root, config.projects.values())
            .remix,
        Some(Some(root.clone()))
    );
    assert_eq!(direct.physical_read_count(), 0);
    let shared = SourceStore::new(Arc::new(FileInventory::from_paths(&[
        root.join("remix-vite/vite.config.ts")
    ])));
    assert_eq!(
        shared
            .inferred_roots_for_projects(&root, config.projects.values())
            .remix,
        Some(Some(root.join("remix-vite")))
    );
    config.projects.get_mut("web").unwrap().type_ = Some(ProjectType::Vitejs);
    assert_eq!(
        shared
            .inferred_roots_for_projects(&root, config.projects.values())
            .vitejs,
        Some(None)
    );
    assert_eq!(shared.physical_read_count(), 1);
}

#[cfg(unix)]
#[test]
fn unreadable_vite_config_is_not_inferred_as_vitejs_or_remix() {
    use std::os::unix::fs::PermissionsExt;
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/unreadable-vite-config");
    let src = base.join("fixture");
    let copy = crate::test_support::materialize_saved_fixture(&src);
    let root = copy.path().canonicalize().unwrap();
    let vite = root.join("vite.config.ts");
    let mut config = crate::config::v2::load_v2_config(&root, None).unwrap_or_default();
    let project = crate::config::v2::schema::Project {
        type_: Some(ProjectType::Vitejs),
        ..Default::default()
    };
    config.projects.insert("web".into(), project);

    let clean = base.join("clean").canonicalize().unwrap();
    let clean_vite = clean.join("vite.config.ts");
    let clean_sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[clean_vite])));
    assert_eq!(
        clean_sources
            .inferred_roots_for_projects(&clean, config.projects.values())
            .vitejs,
        Some(Some(clean.clone()))
    );
    assert!(clean_sources.inferred_root_errors().is_empty());

    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(
        &vite,
    ))));
    std::fs::set_permissions(&vite, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&vite).is_ok() {
        std::fs::set_permissions(&vite, std::fs::Permissions::from_mode(0o644)).unwrap();
        return;
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        assert_eq!(
            sources
                .inferred_roots_for_projects(&root, config.projects.values())
                .vitejs,
            Some(None)
        );
        let mut remix_cfg = config.clone();
        remix_cfg.projects.get_mut("web").unwrap().type_ = Some(ProjectType::Remix);
        assert_eq!(
            sources
                .inferred_roots_for_projects(&root, remix_cfg.projects.values())
                .remix,
            Some(None)
        );
        let errors = sources.inferred_root_errors();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].0, vite);
    }));
    std::fs::set_permissions(&vite, std::fs::Permissions::from_mode(0o644)).unwrap();
    if let Err(payload) = result {
        std::panic::resume_unwind(payload);
    }
}

#[cfg(unix)]
#[test]
fn two_vite_configs_with_one_unreadable_infer_no_root_and_report_file() {
    use std::os::unix::fs::PermissionsExt;
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/unreadable-vite-two-configs");
    let clean = base.join("clean").canonicalize().unwrap();
    let clean_paths = [
        clean.join("apps/alpha/vite.config.ts"),
        clean.join("apps/beta/vite.config.ts"),
    ];
    let mut vite_cfg = crate::config::v2::NoMistakesConfig::default();
    vite_cfg.projects.insert(
        "web".into(),
        crate::config::v2::schema::Project {
            type_: Some(ProjectType::Vitejs),
            ..Default::default()
        },
    );
    let mut remix_cfg = vite_cfg.clone();
    remix_cfg.projects.get_mut("web").unwrap().type_ = Some(ProjectType::Remix);

    let clean_sources = SourceStore::new(Arc::new(FileInventory::from_paths(&clean_paths)));
    assert_eq!(
        clean_sources
            .inferred_roots_for_projects(&clean, vite_cfg.projects.values())
            .vitejs,
        Some(Some(clean.join("apps/alpha")))
    );
    assert_eq!(
        clean_sources
            .inferred_roots_for_projects(&clean, remix_cfg.projects.values())
            .remix,
        Some(Some(clean.join("apps/beta")))
    );
    assert!(clean_sources.inferred_root_errors().is_empty());

    let copy = crate::test_support::materialize_saved_fixture(&base.join("fixture"));
    let root = copy.path().canonicalize().unwrap();
    let alpha = root.join("apps/alpha/vite.config.ts");
    let beta = root.join("apps/beta/vite.config.ts");
    let paths = [alpha.clone(), beta.clone()];

    for locked in [&beta, &alpha] {
        let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
        std::fs::set_permissions(locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(locked).is_ok() {
            std::fs::set_permissions(locked, std::fs::Permissions::from_mode(0o644)).unwrap();
            return;
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            assert_eq!(
                sources
                    .inferred_roots_for_projects(&root, vite_cfg.projects.values())
                    .vitejs,
                Some(None)
            );
            assert_eq!(
                sources
                    .inferred_roots_for_projects(&root, remix_cfg.projects.values())
                    .remix,
                Some(None)
            );
            let errors = sources.inferred_root_errors();
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert_eq!(errors[0].0, *locked);
        }));
        std::fs::set_permissions(locked, std::fs::Permissions::from_mode(0o644)).unwrap();
        if let Err(payload) = result {
            std::panic::resume_unwind(payload);
        }
    }
}
