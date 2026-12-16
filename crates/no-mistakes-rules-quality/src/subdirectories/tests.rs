use super::*;

#[test]
fn files_outside_root_are_skipped_in_first_level_subdirs() {
    let bundle = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/require-files-in-subdirs/outside-and-in");
    let root = bundle.join("root");
    let queues = root.join("queues");
    let outside = bundle.join("outside/unrelated/something.ts");
    let package = queues.join("email/package.json");
    assert!(outside.is_file() && package.is_file());
    let files = vec![outside, package];
    let dirs = first_level_subdirs(&queues, &files, &HashSet::new());
    assert_eq!(dirs, [queues.join("email")]);
    let spec = PackageSpec {
        root: queues,
        required_files: vec!["package.json".into()],
        require_any_of: vec![],
    };
    let mut findings = Vec::new();
    check_subdir(
        &root,
        &dirs[0],
        &spec,
        &files,
        &files.iter().collect(),
        &mut findings,
    )
    .unwrap();
    assert!(findings.is_empty());
}

#[test]
fn root_dir_itself_in_file_list_is_skipped_by_first_level_subdirs() {
    let root = PathBuf::from("agents");
    assert!(first_level_subdirs(&root, std::slice::from_ref(&root), &HashSet::new()).is_empty());
}

#[test]
fn nested_tests_require_recursive_matching() {
    let root = Path::new("agents");
    let files = [root.join("email/index.test.ts")];
    let glob = globset::Glob::new("*.test.*").unwrap().compile_matcher();
    assert!(has_matching_test(root, &files, &glob, false));
    assert!(!has_matching_test(root, &files, &glob, true));
    assert!(first_level_subdirs(root, &files, &HashSet::from(["email"])).is_empty());
}

#[test]
fn missing_globs_and_groups_keep_configured_order() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/require-files-in-subdirs/outside-and-in/root");
    let dir = root.join("queues/email");
    let files = [dir.join("package.json")];
    let spec = PackageSpec {
        root: root.join("queues"),
        required_files: vec!["*.json".into(), "*.ts".into()],
        require_any_of: vec![vec!["package.json".into()], vec!["a".into(), "b".into()]],
    };
    let mut findings = Vec::new();
    check_subdir(
        &root,
        &dir,
        &spec,
        &files,
        &files.iter().collect(),
        &mut findings,
    )
    .unwrap();
    assert_eq!(findings.len(), 2);
    assert_eq!(
        findings[0].message,
        "queues/email: missing required file: *.ts"
    );
    assert_eq!(
        findings[1].message,
        "queues/email: missing required file: a, b"
    );
}
