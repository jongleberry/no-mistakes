use super::*;

#[test]
fn exact_versions_are_reported() {
    for spec in ["1.2.3", "=1.2.3", "v1.2.3", "1.2.3-beta.1", "1.2.3+build.4"] {
        assert!(is_exact_specifier(spec), "{spec}");
    }
}

#[test]
fn whitespace_padded_exact_versions_are_reported() {
    for spec in [
        " 1.2.3",
        "1.2.3 ",
        " =1.2.3",
        "npm:alias-target@ =1.2.3",
        "npm:alias-target@1.2.3 ",
    ] {
        assert!(is_exact_specifier(spec), "{spec}");
    }
}

#[test]
fn whitespace_before_the_alias_protocol_passes() {
    assert!(!is_exact_specifier(" npm:alias-target@1.2.3"));
}

#[test]
fn ranges_and_non_registry_specifiers_pass() {
    for spec in [
        "^1.2.3",
        "~1.2.3",
        ">=1.2.3 <2.0.0",
        "1.2.x",
        "*",
        "workspace:*",
        "workspace:^",
        "catalog:",
        "catalog:react18",
        "file:../local-package",
        "link:../local-package",
        "github:owner/repo",
        "https://example.invalid/package.tgz",
    ] {
        assert!(!is_exact_specifier(spec), "{spec}");
    }
}

#[test]
fn exact_npm_aliases_are_reported() {
    for spec in [
        "npm:alias-target@1.2.3",
        "npm:alias-target@=1.2.3",
        "npm:alias-target@v1.2.3",
        "npm:alias-target@1.2.3-beta.1",
        "npm:@scope/alias-target@1.2.3",
    ] {
        assert!(is_exact_specifier(spec), "{spec}");
    }
}

#[test]
fn ranged_and_incomplete_npm_aliases_pass() {
    for spec in [
        "npm:alias-target@^1.2.3",
        "npm:@scope/alias-target@~1.2.3",
        "npm:alias-target",
        "npm:@scope/alias-target",
        "npm:alias-target@",
    ] {
        assert!(!is_exact_specifier(spec), "{spec}");
    }
}

#[test]
fn manifest_findings_use_dependency_key_lines_and_sorted_names() {
    let root = Path::new("/repo");
    let path = root.join("packages/app/package.json");
    let json = serde_json::json!({
        "dependencies": {
            "zz-exact": "1.2.3",
            "aa-exact": "=2.3.4",
            "aa-range": "^2.3.4",
            "aa-allowed": "3.4.5"
        },
        "devDependencies": { "dd-exact": "v4.5.6" },
        "optionalDependencies": { "od-exact": "5.6.7-beta.1" },
        "peerDependencies": { "pd-alias": "npm:pd-target@6.7.8" },
        "packageManager": "pnpm@10.0.0",
        "pnpm": { "overrides": { "override-exact": "7.8.9" } }
    });
    let findings = check_package_json_value(
        &path,
        root,
        &json,
        &|key| match key.to_string().as_str() {
            "dependencies.zz-exact" => Some(11),
            "dependencies.aa-exact" => Some(9),
            "devDependencies.dd-exact" => Some(15),
            "optionalDependencies.od-exact" => Some(19),
            "peerDependencies.pd-alias" => Some(23),
            _ => None,
        },
        &|name| name == "aa-allowed",
    );
    let rows: Vec<_> = findings
        .iter()
        .map(|finding| (finding.target.as_deref().unwrap(), finding.line))
        .collect();
    assert_eq!(
        rows,
        [
            ("aa-exact", 9),
            ("zz-exact", 11),
            ("dd-exact", 15),
            ("od-exact", 19),
            ("pd-alias", 23),
        ]
    );
    assert!(findings
        .iter()
        .all(|finding| finding.file == "packages/app/package.json"));
}
