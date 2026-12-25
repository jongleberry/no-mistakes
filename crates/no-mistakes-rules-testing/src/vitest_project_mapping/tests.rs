use super::projects::{build_project_globs, matching_projects, VitestProject};
use super::*;
use std::path::PathBuf;

fn project(
    name: &str,
    explicit: bool,
    scope: Option<&str>,
    include: &[&str],
    exclude: &[&str],
) -> VitestProject {
    VitestProject {
        name: name.to_string(),
        explicit,
        scope: scope.map(str::to_string),
        include: include.iter().map(|s| (*s).to_string()).collect(),
        unproven_include: Vec::new(),
        exclude: exclude.iter().map(|s| (*s).to_string()).collect(),
    }
}

#[test]
fn matching_projects_prefers_deepest_config_scope() {
    let projects = build_project_globs(&[
        project("root", false, None, &["**/*.test.ts"], &[]),
        project(
            "app",
            false,
            Some("./packages/app"),
            &["packages/app/**/*.test.ts"],
            &[],
        ),
    ])
    .unwrap();

    assert_eq!(
        matching_projects("packages/app/routes.test.ts", &projects),
        vec![("app".to_string(), true)]
    );
}

#[test]
fn matching_projects_keeps_explicit_projects_with_scoped_configs() {
    let projects = build_project_globs(&[
        project("explicit", true, None, &["packages/app/**/*.test.ts"], &[]),
        project(
            "app",
            false,
            Some("packages/app"),
            &["packages/app/**/*.test.ts"],
            &[],
        ),
    ])
    .unwrap();

    assert_eq!(
        matching_projects("packages/app/routes.test.ts", &projects),
        vec![("explicit".to_string(), true), ("app".to_string(), true)]
    );
}

#[test]
fn scan_projects_reports_unmapped_and_ambiguous_files() {
    let root = PathBuf::from("/repo");
    let projects = vec![
        project(
            "unit-a",
            false,
            None,
            &["src/a.test.ts", "src/shared.test.ts"],
            &[],
        ),
        project("unit-b", false, None, &["src/shared.test.ts"], &[]),
    ];
    let files = vec![
        root.join("src/a.test.ts"),
        root.join("src/shared.test.ts"),
        root.join("src/unmapped.test.ts"),
        root.join("src/__tests__/widget.mjsx"),
        root.join("src/not-a-test.ts"),
    ];
    let findings = scan_projects(
        &root,
        &Options::default(),
        &files,
        std::slice::from_ref(&root),
        &projects,
    )
    .unwrap();
    assert_eq!(findings.len(), 3, "{findings:#?}");
    assert_eq!(findings[0].file, "src/__tests__/widget.mjsx");
    assert!(findings[0].message.contains("does not map"));
    assert_eq!(findings[1].file, "src/shared.test.ts");
    assert!(findings[1].message.contains("multiple Vitest projects"));
    assert_eq!(findings[1].target.as_deref(), Some("unit-a,unit-b"));
    assert_eq!(findings[2].file, "src/unmapped.test.ts");
    assert!(findings[2].message.contains("does not map"));
}

#[test]
fn scan_projects_honors_scopes_and_custom_extensions() {
    let root = PathBuf::from("/repo");
    let projects = vec![project("custom", true, None, &["backend/*.spec.ts"], &[])];
    let opts = Options {
        scopes: vec!["./backend/../backend".to_string()],
        test_extensions: vec![".spec.ts".to_string()],
        explicit_projects_only: false,
    };
    let files = vec![
        root.join("backend/a.spec.ts"),
        root.join("backend/b.test.ts"),
        root.join("web/c.spec.ts"),
    ];
    let findings =
        scan_projects(&root, &opts, &files, std::slice::from_ref(&root), &projects).unwrap();
    assert!(findings.is_empty(), "{findings:#?}");
    assert!(scan_projects(&root, &opts, &[], &[], &projects)
        .unwrap()
        .is_empty());
    let unowned = scan_projects(&root, &opts, &files, &[], &[]).unwrap();
    assert_eq!(unowned.len(), 1, "{unowned:#?}");
    assert_eq!(unowned[0].file, "backend/a.spec.ts");
    assert!(unowned[0].message.contains("none is configured"));
}

#[test]
fn matching_paths_include_repo_relative_fallback_once() {
    let root = PathBuf::from("/repo");
    let file = root.join("src/a.test.ts");

    assert_eq!(
        relative_paths_for_matching(&root, &file, std::slice::from_ref(&root)),
        vec!["src/a.test.ts".to_string()]
    );
    assert_eq!(
        relative_paths_for_matching(&root, &file, &[]),
        vec!["src/a.test.ts".to_string()]
    );
}

/// A config whose `include` was only partly read can own a test, which is neither a
/// second owner nor proof that no project owns it.
#[test]
fn a_possible_owner_is_not_a_finding() {
    let root = PathBuf::from("/repo");
    let mut unread = project("unit", false, None, &["src/**/*.test.ts"], &[]);
    unread.unproven_include = vec!["**/*.test.ts".to_string()];
    let browser = project("browser", false, None, &["e2e/**/*.test.ts"], &[]);
    let files = ["src/a.test.ts", "e2e/b.test.ts", "tools/c.test.ts"].map(|file| root.join(file));

    let findings =
        scan_projects(&root, &Options::default(), &files, &[], &[unread, browser]).unwrap();

    assert!(findings.is_empty(), "{findings:#?}");
}
