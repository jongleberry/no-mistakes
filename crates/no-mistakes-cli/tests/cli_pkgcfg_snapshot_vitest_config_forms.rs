use super::check_json_snapshot::assert_saved_fixture;
use std::path::PathBuf;

/// Check one runner config per file in `forms/`: a config is read, or it is `incomplete`.
fn assert_forms(snapshot: &str, fixture: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture);
    let mut configs = std::fs::read_dir(root.join("forms"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "yml"))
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
    assert_saved_fixture(snapshot, &cases);
}

/// `vitest-project-mapping` and `test-no-unmocked-dynamic-imports` over every form.
#[test]
fn every_vitest_config_form_json_matches_snapshot() {
    assert_forms("vitest_config_forms", "vitest-config-forms");
}

/// `vitest-project-mapping` over configs whose tests live below another `root`.
#[test]
fn every_vitest_config_root_json_matches_snapshot() {
    assert_forms("vitest_config_roots", "vitest-config-roots");
}

/// Every rule that reads Vitest projects, over configs that can own more tests than
/// were read. `include-read` is the readable twin of `include`.
#[test]
fn every_consumer_of_an_unread_vitest_config_json_matches_snapshot() {
    assert_forms("vitest_config_owners", "vitest-config-owners");
}

/// Presets stay projects that are not proven. A field that selects no tests, such as
/// `retry` or `env`, and Node's own names never make a config `incomplete`.
#[test]
fn every_ordinary_vitest_config_json_matches_snapshot() {
    assert_forms("vitest_config_ordinary", "vitest-config-ordinary");
}

/// Packages whose config is read next to packages whose config is not.
#[test]
fn every_vitest_package_config_json_matches_snapshot() {
    assert_forms("vitest_config_packages", "vitest-config-packages");
}

/// A `root`, a merged base or a changed `exclude` list that was not read. The rules
/// judge no test that Vitest can leave out, and name the config as `incomplete`.
#[test]
fn every_unread_vitest_config_part_json_matches_snapshot() {
    assert_forms("vitest_config_unread_parts", "vitest-config-unread-parts");
}

#[test]
fn vitest_mapping_skips_bun_tests_but_keeps_mixed_and_type_only_imports() {
    assert_saved_fixture(
        "vitest_project_mapping_bun",
        &[super::check_json_case::case(
            "bun",
            "test-cases/rules/vitest-project-mapping/bun",
            ".no-mistakes.yml",
        )],
    );
}

#[test]
fn vitest_mapping_skips_playwright_ownership_and_test_imports() {
    let case = super::check_json_case::case(
        "mixed",
        "test-cases/rules/vitest-project-mapping/playwright",
        ".no-mistakes.yml",
    );
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "vitest_project_mapping_playwright",
        &[case],
        &[],
        &[],
    );
    let unmatched = reports["mixed"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["file"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(unmatched, ["e2e/ignored.spec.ts", "src/orphan.spec.ts"]);
}

#[test]
fn vitest_mapping_distinguishes_playwright_globs_and_unknown_selection() {
    use super::check_json_case::case;
    assert_saved_fixture(
        "vitest_project_mapping_playwright_patterns",
        &[
            case(
                "ranges",
                "test-cases/rules/vitest-project-mapping/playwright-ranges",
                ".no-mistakes.yml",
            ),
            case(
                "extglob",
                "test-cases/rules/vitest-project-mapping/playwright-extglob",
                ".no-mistakes.yml",
            ),
            case(
                "replacement",
                "test-cases/rules/vitest-project-mapping/playwright-replacement",
                ".no-mistakes.yml",
            ),
            case(
                "addition",
                "test-cases/rules/vitest-project-mapping/playwright-addition",
                ".no-mistakes.yml",
            ),
            case(
                "case",
                "test-cases/rules/vitest-project-mapping/playwright-case",
                ".no-mistakes.yml",
            ),
            case(
                "shared",
                "test-cases/rules/vitest-project-mapping/playwright-shared",
                ".no-mistakes.yml",
            ),
            case(
                "empty",
                "test-cases/rules/vitest-project-mapping/playwright-empty",
                ".no-mistakes.yml",
            ),
            case(
                "prefix",
                "test-cases/rules/vitest-project-mapping/playwright-prefix",
                ".no-mistakes.yml",
            ),
            case(
                "globs",
                "test-cases/rules/vitest-project-mapping/playwright-globs",
                ".no-mistakes.yml",
            ),
            case(
                "overrides",
                "test-cases/rules/vitest-project-mapping/playwright-overrides",
                ".no-mistakes.yml",
            ),
            case(
                "opaque",
                "test-cases/rules/vitest-project-mapping/playwright-opaque",
                ".no-mistakes.yml",
            ),
            case(
                "unknown",
                "test-cases/rules/vitest-project-mapping/playwright-unknown",
                ".no-mistakes.yml",
            ),
        ],
    );
}

/// A file that imports Vitest's test API keeps its finding, whether the Playwright
/// config cannot be read or its folder covers the file.
#[test]
fn vitest_mapping_reports_vitest_imports_despite_playwright() {
    use super::check_json_case::case;
    assert_saved_fixture(
        "vitest_project_mapping_vitest_imports",
        &[
            case(
                "unread",
                "test-cases/rules/vitest-project-mapping/playwright-vitest-import",
                ".no-mistakes.yml",
            ),
            case(
                "selected",
                "test-cases/rules/vitest-project-mapping/playwright-vitest-selected",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn vitest_mapping_prepares_playwright_in_the_shared_store() {
    use no_mistakes_core::codebase::{rules, ts_resolver, ts_source::VisiblePathSnapshot};
    let (_, root, path) = super::check_json_case::case(
        "mixed",
        "test-cases/rules/vitest-project-mapping/playwright",
        ".no-mistakes.yml",
    );
    let mut config = no_mistakes::config::v2::load_v2_config(&root, Some(&path)).unwrap();
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let tsconfig = ts_resolver::resolve_tsconfig_from_visible_and_sources(
        None,
        &root,
        &visible,
        sources.as_ref(),
    )
    .unwrap();
    rules::prepare_runner_projects(&root, &mut config, &visible, &sources, &tsconfig);
    let reads = sources.physical_read_count();
    let playwright = visible
        .iter()
        .find(|file| file.ends_with("playwright.config.ts"))
        .unwrap();
    sources.read_source_path(playwright).unwrap();
    assert_eq!(sources.physical_read_count(), reads);
}
