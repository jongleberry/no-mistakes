use super::discovery::config_files;
use super::{
    build_globset, build_regexes, extract_test_property_strings, extract_test_regexes,
    NoMistakesConfig, Path, PathBuf, Result, TestFilter,
};
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::paths::normalize_matcher_patterns;

fn setup_files_for_test(
    root: &Path,
    config: &NoMistakesConfig,
    rel_path: String,
) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for config_file in config_files(root, config) {
        let source = std::fs::read_to_string(&config_file.path)?;
        let base = config_file.path.parent().unwrap_or(root);
        let includes = normalize_matcher_patterns(root, base, config_file.includes(&source));
        let excludes = normalize_matcher_patterns(
            root,
            base,
            extract_test_property_strings(&source, "exclude"),
        );
        let filter = TestFilter {
            alternatives: Vec::new(),
            include: build_globset(&includes)?,
            include_regex: build_regexes(&extract_test_regexes(&source))?,
            exclude: build_globset(&excludes)?,
            required: None,
        };
        if filter.is_match(&rel_path) {
            files.extend(super::setup_files_from_configs_inner(
                root,
                vec![(
                    config_file.path.clone(),
                    config_file.runner == super::discovery::Runner::Jest,
                )],
                None,
                None,
            )?);
        }
    }
    files.sort();
    files.dedup();
    Ok(files)
}

#[test]
fn setup_files_for_test_uses_default_globs_when_config_has_no_matcher() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    );
    let mut config = NoMistakesConfig::default();
    config.tests.jest.configs = Some(crate::config::v2::schema::StringOrList::One(
        "jest.no-match.config.cjs".to_string(),
    ));
    let files = setup_files_for_test(&root, &config, "tests/good.test.mts".to_string()).unwrap();
    assert!(files
        .iter()
        .any(|path| path.ends_with("tests/setup-jest.mts")));
}

#[test]
fn setup_files_resolves_jest_root_dir_entries() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    );
    let mut config = NoMistakesConfig::default();
    config.tests.jest.configs = Some(crate::config::v2::schema::StringOrList::One(
        "jest.root-dir.config.cjs".to_string(),
    ));
    let files = setup_files_for_test(&root, &config, "tests/good.test.mts".to_string()).unwrap();
    assert!(files
        .iter()
        .any(|path| path.ends_with("tests/setup-jest.mts")));
}

#[test]
fn setup_files_resolves_jest_root_dir_from_config_directory() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    );
    let mut config = NoMistakesConfig::default();
    config.tests.jest.configs = Some(crate::config::v2::schema::StringOrList::One(
        "packages/nested/jest.config.cjs".to_string(),
    ));
    let files = setup_files_for_test(
        &root,
        &config,
        "packages/nested/example.test.mts".to_string(),
    )
    .unwrap();
    assert!(files
        .iter()
        .any(|path| path.ends_with("packages/nested/setup-jest.mts")));
}
