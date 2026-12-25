#[test]
fn scoped_seed_diagnostics_keep_fileless_and_skip_duplicates() {
    let file = PathBuf::from("/repo/src/a.ts");
    let other = PathBuf::from("/repo/src/b.ts");
    let duplicate = crate::codebase::ts_resolver::TsConfigDiagnostic {
        kind: crate::codebase::ts_resolver::TsConfigDiagnosticKind::AmbiguousOwnership,
        config: None,
        file: Some(file.clone()),
        line: None,
        detail: "dup".into(),
        candidates: Vec::new(),
    };
    let fileless = crate::codebase::ts_resolver::TsConfigDiagnostic {
        kind: crate::codebase::ts_resolver::TsConfigDiagnosticKind::InvalidConfig,
        config: None,
        file: None,
        line: None,
        detail: "global".into(),
        candidates: Vec::new(),
    };
    let outside = crate::codebase::ts_resolver::TsConfigDiagnostic {
        kind: crate::codebase::ts_resolver::TsConfigDiagnosticKind::AmbiguousOwnership,
        config: None,
        file: Some(other),
        line: None,
        detail: "out".into(),
        candidates: Vec::new(),
    };
    let entries = [graph::NodeEntry {
        node: graph::NodeId::file(file),
        depth: 0,
        via: Vec::new(),
    }];
    let mut runtime = vec![duplicate.clone()];
    extend_scoped_seed_diagnostics(
        &mut runtime,
        &[duplicate.clone(), fileless.clone(), outside],
        &entries,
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
    let diagnostic = crate::codebase::ts_resolver::TsConfigDiagnostic {
        kind: crate::codebase::ts_resolver::TsConfigDiagnosticKind::AmbiguousOwnership,
        config: None,
        file: Some(canonical),
        line: None,
        detail: "symlink".into(),
        candidates: Vec::new(),
    };
    let entries = [graph::NodeEntry {
        node: graph::NodeId::file(lexical),
        depth: 0,
        via: Vec::new(),
    }];
    let mut runtime = Vec::new();
    extend_scoped_seed_diagnostics(&mut runtime, std::slice::from_ref(&diagnostic), &entries);
    assert_eq!(runtime, vec![diagnostic]);
}
