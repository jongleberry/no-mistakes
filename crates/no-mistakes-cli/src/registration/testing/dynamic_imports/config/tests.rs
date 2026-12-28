use super::{discovery, Result};
use super::{NoMistakesConfig, Path, PathBuf, TestFilter};
use no_mistakes_core::config::v2::schema::{Project, RuleDef};

mod rule_targets;

pub(super) fn config_files(root: &Path, config: &NoMistakesConfig) -> Vec<discovery::ConfigFile> {
    let visible_files = no_mistakes_core::codebase::ts_source::discover_files(root, &[]);
    discovery::config_files_from_visible(root, config, &visible_files)
}

/// The rule's own filter from raw configs, without prepared runner projects.
pub(super) fn test_filter(root: &Path, config: &NoMistakesConfig) -> Result<TestFilter> {
    let targets = super::rule_targets::prepare(root, config, None)?;
    let files = config_files(root, config);
    super::filter::rule_filter(root, &files, None, &targets, Vec::new(), true)
}

fn apply_rule_to_projects(config: &mut NoMistakesConfig, projects: &[&str]) {
    config.rules.push(RuleDef {
        rule: super::super::RULE_ID.to_string(),
        projects: projects
            .iter()
            .map(|project| (*project).to_string())
            .collect(),
        ..Default::default()
    });
}

#[test]
fn default_filter_matches_vitest_and_jest_test_files() {
    let config = NoMistakesConfig::default();
    let filter = test_filter(Path::new("."), &config).unwrap();
    assert!(filter.is_match("src/a.test.mts"));
    assert!(filter.is_match("src/a.spec.ts"));
    assert!(filter.is_match("src/__tests__/a.js"));
    assert!(!filter.is_match("src/a.mts"));
}

#[test]
fn project_include_restricts_default_test_globs() {
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "storybook".to_string(),
        Project {
            root: Some("web/storybook".to_string()),
            include: vec!["**/*.test.tsx".to_string()],
            ..Default::default()
        },
    );
    config.projects.insert(
        "root-tests".to_string(),
        Project {
            include: vec!["tests/**/*.test.ts".to_string()],
            ..Default::default()
        },
    );
    config.projects.insert(
        "other".to_string(),
        Project {
            include: vec!["other/**/*.test.ts".to_string()],
            ..Default::default()
        },
    );
    apply_rule_to_projects(&mut config, &["storybook", "root-tests"]);
    let filter = test_filter(Path::new("."), &config).unwrap();
    assert!(filter.is_match("web/storybook/__tests__/a.test.tsx"));
    assert!(filter.is_match("tests/a.test.ts"));
    assert!(!filter.is_match("web/components/a.test.tsx"));
    assert!(!filter.is_match("other/a.test.ts"));
}

#[test]
fn project_include_does_not_widen_to_config_test_globs() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    );
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "focused".to_string(),
        Project {
            root: Some("tests".to_string()),
            include: vec!["good.test.mts".to_string()],
            ..Default::default()
        },
    );
    apply_rule_to_projects(&mut config, &["focused"]);
    config.tests.vitest.configs = Some(no_mistakes_core::config::v2::schema::StringOrList::One(
        "vitest.config.mts".to_string(),
    ));

    let filter = test_filter(&root, &config).unwrap();
    assert!(filter.is_match("tests/good.test.mts"));
    assert!(!filter.is_match("tests/bad.test.mts"));
}

#[test]
fn scoped_glob_leaves_root_project_includes_unprefixed() {
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "root-tests".to_string(),
        Project {
            root: Some(".".to_string()),
            include: vec!["tests/**/*.test.ts".to_string()],
            ..Default::default()
        },
    );
    config.projects.insert(
        "storybook".to_string(),
        Project {
            root: Some("web/storybook".to_string()),
            include: vec!["./**/*.test.tsx".to_string()],
            ..Default::default()
        },
    );
    apply_rule_to_projects(&mut config, &["root-tests", "storybook"]);
    let filter = test_filter(Path::new("."), &config).unwrap();
    assert!(filter.is_match("tests/example.test.ts"));
    assert!(filter.is_match("web/storybook/example.test.tsx"));
    assert!(!filter.is_match("web/storybook/example.test.ts"));
}

pub(super) fn setup_files(root: &Path, config: &NoMistakesConfig) -> Result<Vec<PathBuf>> {
    let cfg_files = config_files(root, config)
        .into_iter()
        .map(|config| config.path)
        .collect::<Vec<_>>();
    super::setup_files_from_configs_inner(root, cfg_files, None, None)
}

#[test]
fn setup_files_resolves_config_relative_existing_files() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    );
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let files = setup_files(&root, &config).unwrap();
    assert!(files
        .iter()
        .any(|path| path.ends_with("tests/setup-vitest.mts")));
    assert!(files
        .iter()
        .any(|path| path.ends_with("tests/setup-jest.mts")));
    assert!(files
        .iter()
        .any(|path| path.ends_with("tests/setup-jest-after-env.mts")));
}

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
