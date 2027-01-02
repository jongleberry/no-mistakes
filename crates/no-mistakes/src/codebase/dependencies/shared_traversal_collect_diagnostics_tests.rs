use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};

fn diagnostic(file: Option<&str>) -> TsConfigDiagnostic {
    TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::AmbiguousOwnership,
        config: None,
        file: file.map(PathBuf::from),
        line: None,
        detail: "two configs claim this source".to_string(),
        candidates: Vec::new(),
    }
}

#[test]
fn ordinary_diagnostics_exclude_portable_path_aliases_only() {
    let cases: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/integration/napi-fixture-paths/fixture/paths.json"
    )))
    .unwrap();
    for case in cases["accepted"].as_array().unwrap() {
        let root = Path::new(case["root"].as_str().unwrap());
        let file = case["file"].as_str().unwrap();
        let expected = case["expected"].as_str().unwrap();
        let excluded = HashSet::from([root.join(expected)]);
        if cfg!(not(windows)) && file == r"src\config-client.ts" {
            assert!(
                super::ordinary_diagnostic_visible(root, &diagnostic(Some(file)), &excluded),
                "POSIX literal backslash must not be a portable path alias: {file}"
            );
        } else {
            assert!(
                !super::ordinary_diagnostic_visible(root, &diagnostic(Some(file)), &excluded),
                "accepted path alias: {file}"
            );
        }
        assert!(
            super::ordinary_diagnostic_visible(root, &diagnostic(Some(file)), &HashSet::new()),
            "empty exclusion set: {file}"
        );
        assert!(
            super::ordinary_diagnostic_visible(root, &diagnostic(None), &excluded),
            "diagnostic without a file: {file}"
        );
        assert!(
            super::ordinary_diagnostic_visible(
                root,
                &diagnostic(Some(file)),
                &HashSet::from([root.join("different.ts")])
            ),
            "different excluded file: {file}"
        );
    }
    for case in cases["rejected"].as_array().unwrap() {
        let root = Path::new(case["root"].as_str().unwrap());
        let file = case["file"].as_str().unwrap();
        let excluded = HashSet::from([root.join("setup.ts")]);
        assert!(
            super::ordinary_diagnostic_visible(root, &diagnostic(Some(file)), &excluded),
            "outside or unknown path: {file}"
        );
    }
    #[cfg(unix)]
    {
        let distinct = &cases["diagnosticDistinctPaths"];
        let root = Path::new(distinct["root"].as_str().unwrap());
        let file = distinct["file"].as_str().unwrap();
        let excluded = HashSet::from([root.join(distinct["excluded"].as_str().unwrap())]);
        assert!(
            super::ordinary_diagnostic_visible(root, &diagnostic(Some(file)), &excluded),
            "POSIX literal backslash must remain distinct from a path separator"
        );
    }
}

#[test]
fn prepared_traversal_isolates_provenance_with_compute() {
    let collect = include_str!("shared_traversal_collect.rs");
    let compute = collect
        .split("cached_traversal_entries(")
        .nth(1)
        .expect("prepared collect caches traversal entries");
    assert!(
        compute.contains("provenance_for"),
        "provenance selection must run inside the isolated cache compute"
    );
}

#[test]
fn scoped_seed_diagnostics_keep_fileless_and_skip_duplicates() {
    let file = PathBuf::from("/repo/src/a.ts");
    let other = PathBuf::from("/repo/src/b.ts");
    let duplicate = TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::AmbiguousOwnership,
        config: None,
        file: Some(file.clone()),
        line: None,
        detail: "dup".into(),
        candidates: Vec::new(),
    };
    let fileless = TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::InvalidConfig,
        config: None,
        file: None,
        line: None,
        detail: "global".into(),
        candidates: Vec::new(),
    };
    let outside = TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::AmbiguousOwnership,
        config: None,
        file: Some(other),
        line: None,
        detail: "out".into(),
        candidates: Vec::new(),
    };
    let entries = [super::graph::NodeEntry {
        node: super::graph::NodeId::file(file),
        depth: 0,
        via: Vec::new(),
        roles: super::graph::ImportRoles::EMPTY,
        uncertain: false,
    }];
    let mut runtime = vec![duplicate.clone()];
    super::extend_scoped_seed_diagnostics(
        &mut runtime,
        &[duplicate.clone(), fileless.clone(), outside],
        &[],
        &entries,
        None,
        None,
    );
    assert_eq!(runtime, vec![duplicate, fileless]);
}

#[cfg(unix)]
#[test]
fn scoped_seed_diagnostics_match_symlink_spellings() {
    let lexical = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/symlink-workspace/link/src/value.ts"),
    );
    let canonical = crate::codebase::ts_resolver::normalize_path(&lexical.canonicalize().unwrap());
    assert_ne!(canonical, lexical);
    let diagnostic = TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::AmbiguousOwnership,
        config: None,
        file: Some(canonical),
        line: None,
        detail: "symlink".into(),
        candidates: Vec::new(),
    };
    let entries = [super::graph::NodeEntry {
        node: super::graph::NodeId::file(lexical),
        depth: 0,
        via: Vec::new(),
        roles: super::graph::ImportRoles::EMPTY,
        uncertain: false,
    }];
    let mut runtime = Vec::new();
    super::extend_scoped_seed_diagnostics(
        &mut runtime,
        std::slice::from_ref(&diagnostic),
        &[],
        &entries,
        None,
        None,
    );
    assert_eq!(runtime, vec![diagnostic]);
}
