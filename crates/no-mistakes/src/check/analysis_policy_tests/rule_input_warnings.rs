use super::*;

fn check(config: &str, only: &[&str]) -> check_runner::CheckResults {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/rule-input-warnings/fixture");
    check_runner::run_all_with_options(
        root,
        Some(config.into()),
        None,
        false,
        false,
        check_runner::AnalysisOptions {
            only: only.iter().map(|id| (*id).to_owned()).collect(),
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
fn empty_and_unsupported_selectors_warn_without_failing() {
    let report = check("unsupported.yml", &[]);
    assert!(!has_failures(&report));
    assert!(report.rules.is_empty());
    assert_eq!(report.warnings.len(), 10);
    insta::assert_snapshot!("unsupported_sources", report.warnings.join("\n"));
}

#[test]
fn mixed_supported_or_disabled_selectors_are_quiet() {
    let report = check("supported.yml", &[]);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert!(!has_failures(&report));
}

#[test]
fn only_selected_applications_warn() {
    let report = check("unsupported.yml", &["duplication"]);
    assert_eq!(report.warnings.len(), 1);
    assert!(report.warnings[0].starts_with("duplication: include"));
}
