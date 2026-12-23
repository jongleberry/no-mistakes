use super::check_json_snapshot::assert_saved_fixture;
use std::path::PathBuf;

/// `vitest-project-mapping` and `test-no-unmocked-dynamic-imports` over one
/// runner config per file in `forms/`: a config is read, or it is `incomplete`.
#[test]
fn every_vitest_config_form_json_matches_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-config-forms");
    let mut configs = std::fs::read_dir(root.join("forms"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    configs.sort();
    let forms = configs
        .iter()
        .map(|config| config.file_stem().unwrap().to_str().unwrap())
        .collect::<Vec<_>>();
    let cases = forms
        .iter()
        .zip(&configs)
        .map(|(form, config)| (*form, root.clone(), config.clone()))
        .collect::<Vec<_>>();
    assert_saved_fixture("vitest_config_forms", &cases);
}
