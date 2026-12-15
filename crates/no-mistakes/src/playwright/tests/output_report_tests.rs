#[test]
fn report_json_surfaces_project_selection_errors() {
    let root = fixture_path(&["nextjs-coverage", "covered"]);
    let error = report_json(
        PlaywrightReportKind::Check,
        PlaywrightReportOptions {
            project: Some("missing-project".to_string()),
            ..report_options(root)
        },
    )
    .unwrap_err();

    assert!(error.to_string().contains("missing-project"));
}

#[test]
fn report_json_related_requires_files_before_settings() {
    let root = fixture_path(&["nextjs-coverage", "covered"]);
    let error = report_json(
        PlaywrightReportKind::Related,
        PlaywrightReportOptions {
            project: Some("missing-project".to_string()),
            ..report_options(root)
        },
    )
    .unwrap_err();

    assert_eq!(error.to_string(), "files must contain at least one file");
}

#[test]
fn report_json_accepts_project_selection_before_analysis() {
    let root = fixture_path(&["integration-tests", "basic"]);
    let error = report_json(
        PlaywrightReportKind::Check,
        PlaywrightReportOptions {
            project: Some("pw-unit".to_string()),
            ..report_options(root)
        },
    )
    .unwrap_err();

    assert!(
        error.to_string().contains("no Next.js page routes found"),
        "{error:#}"
    );
}

#[test]
fn report_json_surfaces_analysis_errors() {
    let root = fixture_path(&["ast-snippets", "main", "invalid-test-source"]);
    let error = report_json(PlaywrightReportKind::Check, report_options(root)).unwrap_err();

    assert!(error.to_string().contains("no Next.js page routes found"));
}
