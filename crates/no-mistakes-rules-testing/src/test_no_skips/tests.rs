use super::*;

fn facts(source: &str) -> RustFileFacts {
    parse_rust_file_facts(source).expect("valid Rust source")
}

fn no_loader(_: &Path) -> Option<RustModuleLoadOutcome> {
    None
}

#[test]
fn strict_scan_returns_findings_when_no_child_gap_exists() {
    let facts = facts("#[test]\n#[ignore]\nfn skipped() {}\n");
    let findings = scan_rust_facts(
        "parent.rs",
        Path::new("parent.rs"),
        &facts,
        &Options::default(),
        RustModuleRootKind::Standalone,
        &mut no_loader,
    )
    .expect("no module failure");

    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert!(findings[0].message.contains("`skipped`"));
}

#[test]
fn strict_scan_returns_child_load_error() {
    let facts = facts("mod harness;\n#[test]\n#[ignore]\nfn skipped() {}\n");
    let mut failing_loader = |_: &Path| -> Option<RustModuleLoadOutcome> {
        Some(Err(RustModuleLoadError::Read("missing".into())))
    };
    let err = scan_rust_facts(
        "parent.rs",
        Path::new("parent.rs"),
        &facts,
        &Options::default(),
        RustModuleRootKind::Standalone,
        &mut failing_loader,
    )
    .expect_err("the child load failure stays strict");

    assert!(
        err.contains("failed to read Rust module `harness`: missing"),
        "{err}"
    );
}

#[test]
fn partial_scan_keeps_findings_and_records_child_load_error() {
    let facts = facts("mod harness;\n#[test]\n#[ignore]\nfn skipped() {}\n");
    let mut failing_loader = |_: &Path| -> Option<RustModuleLoadOutcome> {
        Some(Err(RustModuleLoadError::Read("missing".into())))
    };
    let mut gap = None;
    let findings = scan_rust_facts_partial(
        "parent.rs",
        Path::new("parent.rs"),
        &facts,
        &Options::default(),
        RustModuleRootKind::Standalone,
        &mut failing_loader,
        &mut gap,
    );

    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(
        gap.as_deref(),
        Some("failed to read Rust module `harness`: missing")
    );
}
