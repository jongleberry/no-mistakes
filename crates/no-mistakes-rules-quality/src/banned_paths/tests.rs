use super::*;

#[test]
fn escapes_only_literal_route_bracket_segments() {
    assert_eq!(
        escape_literal_route_brackets("web/app/[topicType]/**"),
        "web/app/[[]topicType[]]/**"
    );
    assert_eq!(
        escape_literal_route_brackets("web/app/[[...slug]]/**"),
        "web/app/[[][[]...slug[]][]]/**"
    );
    assert_eq!(
        escape_literal_route_brackets("web/app/*.[jt]s"),
        "web/app/*.[jt]s"
    );
    assert_eq!(
        escape_literal_route_brackets("web/app/[topicType].tsx"),
        "web/app/[[]topicType[]].tsx"
    );
    assert_eq!(
        escape_literal_route_brackets("web/app/[topicType"),
        "web/app/[topicType"
    );
}

#[test]
fn invalid_glob_patterns_are_reported() {
    let opts = Options {
        banned_paths: vec![BannedPath {
            glob: "[a-".into(),
            ..Default::default()
        }],
    };
    let error = scan(Path::new("/repo"), &opts, &[], &[]).unwrap_err();
    assert!(error.to_string().contains("invalid glob"), "{error:#}");
}

#[test]
fn project_and_repository_globs_report_repository_paths() {
    let root = Path::new("/repo");
    let project = root.join("app");
    let opts = Options {
        banned_paths: vec![
            BannedPath {
                glob: "./pages/**".into(),
                message: "use routes".into(),
            },
            BannedPath {
                glob: "app/pages/**".into(),
                ..Default::default()
            },
        ],
    };
    let findings = scan(root, &opts, &[project.join("pages/index.ts")], &[project]).unwrap();
    assert_eq!(findings.len(), 2);
    assert!(findings.iter().all(|f| f.file == "app/pages/index.ts"));
    assert!(findings.iter().any(|f| f.message == "use routes"));
    assert!(findings
        .iter()
        .any(|f| f.message == "app/pages/index.ts: path is banned by `app/pages/**`"));
}
