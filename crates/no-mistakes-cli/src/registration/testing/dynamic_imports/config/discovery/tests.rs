use super::super::discovery;
use super::PathBuf;
use super::{config_files, setup_files, test_filter};
use no_mistakes_core::config::v2::NoMistakesConfig;
#[test]
fn explicit_config_files_skip_default_discovery() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    );
    let mut config = NoMistakesConfig::default();
    config.tests.vitest.configs = Some(no_mistakes_core::config::v2::schema::StringOrList::One(
        "jest.config.mjs".to_string(),
    ));
    let files = config_files(&root, &config);
    assert_eq!(files.len(), 1);
    assert!(files[0].path.ends_with("jest.config.mjs"));
}

#[test]
fn invalid_config_globs_do_not_block_default_discovery() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    );
    let mut config = NoMistakesConfig::default();
    config.tests.jest.configs = Some(no_mistakes_core::config::v2::schema::StringOrList::One(
        "[".to_string(),
    ));
    let files = config_files(&root, &config);
    assert!(files
        .iter()
        .any(|file| file.path.ends_with("jest.config.mjs")));
}

#[test]
fn default_config_discovery_normalizes_existing_files() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    );
    let files = config_files(&root, &NoMistakesConfig::default());
    assert!(files
        .iter()
        .any(|file| file.path.ends_with("vitest.config.mts")));
    assert!(files
        .iter()
        .any(|file| file.path.ends_with("jest.config.mjs")));
    assert!(files
        .iter()
        .any(|file| file.path.ends_with("jest.config.cjs")));
}

#[test]
fn default_config_discovery_reads_vitest_commonjs_setup_files() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/integration-tests/vitest-cjs-config/fixture"),
    );

    let files = config_files(&root, &NoMistakesConfig::default());
    let setups = setup_files(&root, &NoMistakesConfig::default()).unwrap();

    assert!(files
        .iter()
        .any(|file| file.path.ends_with("vitest.config.cjs")));
    assert!(setups.iter().any(|file| file.ends_with("setup.ts")));
}

#[test]
fn configured_config_globs_expand_existing_files() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    );
    let mut config = NoMistakesConfig::default();
    config.tests.jest.configs = Some(no_mistakes_core::config::v2::schema::StringOrList::One(
        "jest.config.*".to_string(),
    ));
    let files = config_files(&root, &config);
    assert!(files
        .iter()
        .any(|file| file.path.ends_with("jest.config.mjs")));
    assert!(files
        .iter()
        .any(|file| file.path.ends_with("jest.config.cjs")));
}

#[test]
fn jest_test_regex_does_not_fall_back_to_default_globs() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    );
    let mut config = NoMistakesConfig::default();
    config.tests.jest.configs = Some(no_mistakes_core::config::v2::schema::StringOrList::One(
        "jest.regex.config.cjs".to_string(),
    ));
    let files = config_files(&root, &config);
    let source = std::fs::read_to_string(&files[0].path).unwrap();
    assert!(files[0].includes(&source).is_empty());
}

#[test]
fn vitest_config_without_include_uses_default_globs() {
    let config_file = discovery::ConfigFile {
        path: PathBuf::from("vitest.config.mts"),
        runner: discovery::Runner::Vitest,
    };
    assert!(config_file
        .includes("export default { test: { setupFiles: ['./setup.mts'] } }")
        .iter()
        .any(|pattern| pattern.contains("test")));
}

#[test]
fn test_filter_matches_jest_regex_includes() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    );
    let mut config = NoMistakesConfig::default();
    config.tests.jest.configs = Some(no_mistakes_core::config::v2::schema::StringOrList::One(
        "jest.regex.config.cjs".to_string(),
    ));
    let filter = test_filter(&root, &config).unwrap();
    assert!(filter.is_match("tests/example.regex-test.mts"));
    assert!(!filter.is_match("tests/example.regex-test.ts"));
    assert!(!filter.is_match("tests/plain.test.ts"));
}
