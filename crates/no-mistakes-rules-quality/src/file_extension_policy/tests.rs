#[test]
fn scope_paths_and_colon_files() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf();
    let outside = root.parent().unwrap().join("outside.js");
    assert!(super::check_file(
        &outside,
        &root,
        &std::collections::HashSet::new(),
        &[super::ScopeSpec {
            path: ".".to_string(),
            banned_extensions: vec![".js".to_string()],
        }],
    )
    .is_empty());

    assert_eq!(
        super::parsed_scope_path("/src").map(no_mistakes_invocation::RepoPath::into_string),
        Some("src".to_string())
    );
    assert_eq!(
        super::parsed_scope_path("/").map(no_mistakes_invocation::RepoPath::into_string),
        Some(String::new())
    );
    assert!(super::parsed_scope_path("/../outside").is_none());

    let colon_findings = super::check_file(
        &root.join("src/v:1/legacy.js"),
        &root,
        &std::collections::HashSet::new(),
        &[super::ScopeSpec {
            path: "src".to_string(),
            banned_extensions: vec![".js".to_string()],
        }],
    );
    assert_eq!(colon_findings.len(), 1, "{colon_findings:?}");
    assert_eq!(colon_findings[0].file, "src/v:1/legacy.js");
}

#[cfg(unix)]
#[test]
fn unix_root_level_colon_files_are_checked() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf();
    let findings = super::check_file(
        &root.join("v:1").join("legacy.js"),
        &root,
        &std::collections::HashSet::new(),
        &[super::ScopeSpec {
            path: ".".to_string(),
            banned_extensions: vec![".js".to_string()],
        }],
    );
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].file, "v:1/legacy.js");
}

#[test]
fn invalid_scopes_report_once_and_declarations_are_not_audited() {
    use super::*;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let options = Options {
        scopes: ["../outside", "other", "./src"]
            .map(|path| ScopeSpec {
                path: path.into(),
                banned_extensions: vec![".ts".into()],
            })
            .into(),
        ..Default::default()
    };
    let errors = escaping_scope_findings(&options, "custom.yml");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].file, "custom.yml");
    let allowed = HashSet::from(["src/allowed.ts"]);
    for name in [
        "src/types.d.ts",
        "src/allowed.ts",
        "src/LICENSE",
        "outside.ts",
    ] {
        assert!(check_file(&root.join(name), root, &allowed, &options.scopes).is_empty());
    }
    assert!(!audited(
        &RepoPath::parse("src/types.d.ts").unwrap(),
        &options.scopes
    ));
    assert!(audited(
        &RepoPath::parse("src/index.ts").unwrap(),
        &options.scopes
    ));
}
