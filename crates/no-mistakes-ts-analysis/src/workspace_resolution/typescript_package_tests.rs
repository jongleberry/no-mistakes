use super::*;
use std::collections::HashSet;

fn probe_target(package: &str, specifier: &str, files: &[&str], expected: Option<&str>) {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/codebase-analysis/workspace-main-field/fixture/probes/packages",
    );
    let dir = normalize_path(&root.join(package));
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("package.json")).unwrap()).unwrap();
    let mut versions = TypeVersions::default();
    versions.add_package(&dir, &manifest);
    let workspace = IndexedWorkspaceMap::from_packages(vec![WorkspacePackage {
        name: package.to_owned(),
        dir: dir.clone(),
        entry: manifest["main"].as_str().map(|entry| dir.join(entry)),
        exports: manifest.get("exports").cloned(),
        imports: manifest.get("imports").cloned(),
    }])
    .with_type_versions(versions);
    let visible: HashSet<_> = files
        .iter()
        .map(|name| {
            let file = dir.join(name);
            assert!(file.is_file(), "missing fixture {file:?}");
            file
        })
        .collect();
    let result = workspace.typescript_workspace_target(
        specifier,
        &dir.join("reader.ts"),
        &visible,
        TypeScriptLoad {
            kind: WorkspaceLoadKind::Import,
            mode: TypeScriptResolutionMode::Bundler,
            conditions: &[],
            runtime: None,
            suffixes: None,
            missing: None,
        },
    );
    assert_eq!(result, expected.map(|name| dir.join(name)), "{specifier}");
}

#[test]
fn review_workspace_dotted_legacy_files() {
    for specifier in ["pkg/user.service", "pkg"] {
        probe_target(
            "pkg",
            specifier,
            &["user.service.ts"],
            Some("user.service.ts"),
        );
    }
    probe_target(
        "pkg",
        "pkg/literal.service",
        &["literal.service", "literal.service.ts"],
        Some("literal.service"),
    );
    probe_target(
        "pkg",
        "pkg/other.service",
        &["other.service.js"],
        Some("other.service.js"),
    );
}

#[test]
fn review_workspace_dotted_version_mapping() {
    let file = "mapped/user.service.d.ts";
    probe_target("versioned", "versioned/user.service", &[file], Some(file));
}

#[test]
fn review_workspace_conditions_search_all_types_before_javascript() {
    let files = ["run.js", "api.d.ts", "user.service.ts"];
    for specifier in ["conditional", "conditional/sub", "#local", "#redirect"] {
        probe_target("conditional", specifier, &files, Some("api.d.ts"));
    }
    probe_target("conditional", "conditional/js", &files, Some("run.js"));
    probe_target("conditional", "conditional/exact", &files, None);
}
