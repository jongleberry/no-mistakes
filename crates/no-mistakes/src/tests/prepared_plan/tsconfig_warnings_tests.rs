// no-mistakes-disable-file test-correspondence: included end-to-end plan cases for compiler warnings in prepared_plan/tsconfig_warnings.rs
#[test]
fn warn_on_unaccounted_compiler_configuration() {
    use no_mistakes_invocation::RepoPath;
    let source = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/lilac-tsconfig",
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args =
        super::resource_plan_args(&root, RepoPath::resolve_os_path(&root, "tsconfig.json"));
    args.framework = Some(crate::tests::TestFramework::Vitest);
    let plan = super::generate_plan(&args).unwrap();
    assert!(!plan.fallback_triggered);
    assert!(plan.warnings.iter().any(|warning| {
        warning.r#type == "typescript-config-unaccounted" && warning.file == "tsconfig.json"
    }));
    args.changed_file = vec![RepoPath::resolve_os_path(&root, "config.test.ts")];
    let direct = super::generate_plan(&args).unwrap();
    assert!(direct
        .warnings
        .iter()
        .all(|warning| warning.r#type != "typescript-config-unaccounted"));
}

#[test]
fn warn_on_unaccounted_extended_configuration() {
    use no_mistakes_invocation::RepoPath;
    let root = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/lilac-extends",
    );
    let mut args =
        super::resource_plan_args(&root, RepoPath::resolve_os_path(&root, "shared.json"));
    args.framework = Some(crate::tests::TestFramework::Vitest);
    args.changed_file.push(root.join("tsconfig.base"));
    let plan = super::generate_plan(&args).unwrap();
    for file in ["shared.json", "tsconfig.base"] {
        assert!(
            plan.warnings.iter().any(|warning| {
                warning.r#type == "typescript-config-unaccounted" && warning.file == file
            }),
            "{file}: {:?}",
            plan.warnings
        );
    }

    args.changed_file = vec![root.join("tsconfig.base")];
    let standalone = super::generate_plan(&args).unwrap();
    assert!(standalone.warnings.iter().any(|warning| {
        warning.r#type == "typescript-config-unaccounted" && warning.file == "tsconfig.base"
    }));
}

fn init_git_repo(root: &Path) {
    let run = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(root)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    };
    run(&["init"]);
    run(&["add", "."]);
    run(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.com",
        "commit",
        "-m",
        "init",
    ]);
}

#[test]
fn warn_on_deleted_compiler_configuration() {
    use no_mistakes_invocation::RepoPath;
    let fixtures = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan",
    );

    // Path-only deleted tsconfig.json warns; deleted non-compiler data.json does not.
    let deleted_root = RepoPath::resolve_os_path(&fixtures, "lilac-tsconfig-deleted");
    let mut args = super::resource_plan_args(
        &deleted_root,
        RepoPath::resolve_os_path(&deleted_root, "tsconfig.json"),
    );
    args.framework = Some(crate::tests::TestFramework::Vitest);
    let plan = super::generate_plan(&args).unwrap();
    assert!(!plan.fallback_triggered);
    assert!(plan.warnings.iter().any(|warning| {
        warning.r#type == "typescript-config-unaccounted" && warning.file == "tsconfig.json"
    }));

    let clean_root = RepoPath::resolve_os_path(&fixtures, "lilac-tsconfig-deleted-clean");
    let mut clean_args = super::resource_plan_args(
        &clean_root,
        RepoPath::resolve_os_path(&clean_root, "data.json"),
    );
    clean_args.framework = Some(crate::tests::TestFramework::Vitest);
    let clean_plan = super::generate_plan(&clean_args).unwrap();
    assert!(clean_plan
        .warnings
        .iter()
        .all(|warning| warning.r#type != "typescript-config-unaccounted"));

    // Git --base HEAD~1 deletions warn for both tsconfig.json and extended shared.json.
    for (name, deleted_file) in [
        ("lilac-tsconfig", "tsconfig.json"),
        ("lilac-extends", "shared.json"),
    ] {
        let fixture = crate::test_support::materialize_saved_fixture(&RepoPath::resolve_os_path(
            &fixtures, name,
        ));
        let root = fixture.path().canonicalize().unwrap();
        init_git_repo(&root);
        std::fs::remove_file(root.join(deleted_file)).unwrap();
        for args in [
            vec!["add", "-A"],
            vec![
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.com",
                "commit",
                "-m",
                "delete",
            ],
        ] {
            let status = std::process::Command::new("git")
                .args(&args)
                .current_dir(&root)
                .status()
                .unwrap();
            assert!(status.success(), "git {args:?} failed");
        }
        let mut git_args = super::resource_plan_args(&root, root.join(deleted_file));
        git_args.changed_file.clear();
        git_args.base = Some("HEAD~1".into());
        git_args.framework = Some(crate::tests::TestFramework::Vitest);
        let git_plan = super::generate_plan(&git_args).unwrap();
        assert!(
            git_plan.warnings.iter().any(|warning| {
                warning.r#type == "typescript-config-unaccounted" && warning.file == deleted_file
            }),
            "{name}: {:?}",
            git_plan.warnings
        );
    }

    // A missing tsconfig.json that did not exist in --base HEAD does not warn.
    let absent_fixture = crate::test_support::materialize_saved_fixture(&deleted_root);
    let absent_root = absent_fixture.path().canonicalize().unwrap();
    init_git_repo(&absent_root);
    let mut absent_args = super::resource_plan_args(
        &absent_root,
        RepoPath::resolve_os_path(&absent_root, "tsconfig.json"),
    );
    absent_args.base = Some("HEAD".into());
    absent_args.framework = Some(crate::tests::TestFramework::Vitest);
    let absent_plan = super::generate_plan(&absent_args).unwrap();
    assert!(absent_plan
        .warnings
        .iter()
        .all(|warning| warning.r#type != "typescript-config-unaccounted"));
}

#[test]
fn compiler_config_helpers_classify_names_and_sources() {
    use crate::tests::prepared_plan::{is_compiler_config_name, is_compiler_config_source};

    assert!(!is_compiler_config_name(Path::new("/")));
    assert!(is_compiler_config_name(Path::new("tsconfig.json")));
    assert!(is_compiler_config_name(Path::new("tsconfig.app.json")));
    assert!(is_compiler_config_name(Path::new("jsconfig.build.json")));
    assert!(!is_compiler_config_name(Path::new("data.json")));

    assert!(!is_compiler_config_source("{ invalid jsonc"));
    assert!(!is_compiler_config_source("[]"));
    assert!(is_compiler_config_source(
        r#"{"compilerOptions":{"strict":true}}"#
    ));
    assert!(is_compiler_config_source(
        r#"{"references":[{"path":"./app"}]}"#
    ));
    assert!(!is_compiler_config_source(r#"{"references":[]}"#));
    assert!(!is_compiler_config_source(r#"{"name":"pkg"}"#));
}
