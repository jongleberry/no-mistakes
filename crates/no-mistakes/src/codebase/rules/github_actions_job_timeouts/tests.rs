use super::*;
use std::path::PathBuf;

pub(super) fn fixture(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-job-timeouts/fixture")
            .join(name),
    )
}

// Output cases moved to cli_gha_snapshot_job_timeouts.

#[test]
fn unreadable_workflow_is_skipped() {
    let root = fixture("pass");
    let path = root.join(".github/workflows/missing.yml");
    let sources = super::super::source_store_for_files(&[]);
    let opts = compile_options(Options::default(), None);
    assert!(check_file(&root, &path, &opts, &sources, false).is_empty());
}

#[test]
fn unsupported_partner_option_is_rejected_at_config_load() {
    let root = fixture("effort-policy");
    for (fixture, key) in [
        ("ignored-exclude.yml", "exclude"),
        ("unknown.yml", "unsupported"),
    ] {
        let error = crate::config::v2::load_v2_config(&root, Some(std::path::Path::new(fixture)))
            .unwrap_err()
            .to_string();
        assert!(error.contains(&format!("options.{key}")), "{error}");
    }
}
