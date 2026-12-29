use no_mistakes_core::codebase::check_facts::{
    collect_check_facts, CheckFactMap, CheckFactPlan, CheckFileFacts,
};
use no_mistakes_core::codebase::dependencies::extract::ImportExtractor;
use no_mistakes_core::codebase::rules::{run_check_with_facts, test_no_unmocked_dynamic_imports};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::discover_files;
use no_mistakes_core::config::v2::{load_v2_config, NoMistakesConfig};
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::ast;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn dynamic_import_fixture() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    )
}

fn fact_map(files: Vec<PathBuf>) -> CheckFactMap {
    let mut map = CheckFactMap::default();
    map.files = files;
    map
}

fn file_facts(
    source: Option<&str>,
    parse_error: Option<&str>,
    dynamic_imports: Option<
        no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::ast::TestFacts,
    >,
) -> Arc<CheckFileFacts> {
    let mut facts = CheckFileFacts::default();
    facts.source = source.map(Into::into);
    facts.parse_error = parse_error.map(ToOwned::to_owned);
    facts.dynamic_imports = dynamic_imports.map(Box::new);
    facts.into()
}

fn dynamic_import_test_facts(path: &Path, source: &str) -> Arc<CheckFileFacts> {
    let mut ts = no_mistakes_core::codebase::ts_source::facts::TsFileFacts::default();
    ts.imports = ImportExtractor::for_typescript()
        .unwrap()
        .extract(source)
        .unwrap();
    let mut facts = CheckFileFacts::default();
    facts.ts = ts.into();
    facts.source = Some(source.into());
    facts.dynamic_imports = Some(Box::new(ast::extract(path, source).unwrap()));
    facts.into()
}

#[test]
fn dynamic_import_facts_do_not_discover_ignored_generated_tsconfigs() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/prepared-dynamic-tsconfig-universe");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().to_path_buf();
    let generated_tsconfig = root.join("packages/app/tsconfig.json");
    let mut caller_files = discover_files(&root, &[]);
    assert!(caller_files.contains(&generated_tsconfig));
    caller_files.retain(|path| path != &generated_tsconfig);
    let config = load_v2_config(&root, None).unwrap();
    let facts = collect_check_facts(
        &root,
        caller_files,
        CheckFactPlan {
            imports: true,
            dynamic_imports: true,
            source: true,
            ..Default::default()
        },
    );
    let findings =
        test_no_unmocked_dynamic_imports::check_with_facts(&root, &config, None, &facts).unwrap();
    assert!(findings.iter().any(|finding| {
        finding.file == "packages/app/tests/lazy.test.ts"
            && finding.import.as_deref() == Some("@app/lazy")
            && finding.target.is_none()
    }));
}

#[test]
fn dynamic_import_facts_use_package_scoped_aliases_for_manual_mocks() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/monorepo-tsconfig-catalog");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().to_path_buf();
    let config = load_v2_config(&root, None).unwrap();
    let facts = collect_check_facts(
        &root,
        discover_files(&root, &[]),
        CheckFactPlan {
            imports: true,
            dynamic_imports: true,
            source: true,
            ..Default::default()
        },
    );
    let findings =
        test_no_unmocked_dynamic_imports::check_with_facts(&root, &config, None, &facts).unwrap();
    assert!(findings
        .iter()
        .all(|finding| finding.file != "packages/app/tests/manual-mock.test.ts"));
}

#[test]
fn dynamic_import_facts_remap_symlinked_alias_manual_mocks_to_graph_paths() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/symlink-workspace/link"),
    );
    let facts = collect_check_facts(
        &root,
        discover_files(&root, &[]),
        CheckFactPlan {
            imports: true,
            dynamic_imports: true,
            source: true,
            ..Default::default()
        },
    );
    let findings = test_no_unmocked_dynamic_imports::check_with_facts(
        &root,
        &NoMistakesConfig::default(),
        None,
        &facts,
    )
    .unwrap();
    assert!(findings
        .iter()
        .all(|finding| finding.file != "tests/dynamic-manual-mock.test.ts"));
}

#[test]
fn run_check_with_facts_rejects_missing_prepared_graph_test_facts() {
    let root = dynamic_import_fixture();
    let test = root.join("tests/bad.test.mts");
    let mut shared = fact_map(vec![test]);
    shared.graph_plan = no_mistakes_core::codebase::ts_source::facts::TsFactPlan::imports();
    let error = run_check_with_facts(&root, None, None, &shared).unwrap_err();
    assert!(error
        .to_string()
        .contains("prepared graph facts are missing 1 indexable file"));
    assert!(error.to_string().contains("tests/bad.test.mts"));
    assert!(error
        .downcast_ref::<no_mistakes_core::codebase::check_outcome::CheckInputFailure>()
        .unwrap()
        .file
        .as_ref()
        .unwrap()
        .ends_with("tests/bad.test.mts"));
}

#[test]
fn run_check_with_facts_reports_missing_source_and_dynamic_facts() {
    let root = dynamic_import_fixture();
    let test = root.join("tests/bad.test.mts");
    let mut shared = fact_map(vec![test.clone()]);
    shared.graph_plan = no_mistakes_core::codebase::ts_source::facts::TsFactPlan::imports();
    shared.ts.insert(test.clone(), Default::default());
    assert!(format!(
        "{:#}",
        run_check_with_facts(&root, None, None, &shared).unwrap_err()
    )
    .contains("missing source facts"));
    shared.ts.insert(
        test,
        file_facts(Some("it('x', async () => {})"), None, None),
    );
    assert!(format!(
        "{:#}",
        run_check_with_facts(&root, None, None, &shared).unwrap_err()
    )
    .contains("missing dynamic import facts"));
}

#[test]
fn run_check_with_facts_skips_disabled_parse_errors() {
    let root = dynamic_import_fixture();
    let test = root.join("tests/disabled.test.mts");
    let mut shared = fact_map(vec![test.clone()]);
    shared.graph_plan = no_mistakes_core::codebase::ts_source::facts::TsFactPlan::imports();
    shared.ts.insert(
        test,
        file_facts(
            Some(
                "// no-mistakes-disable-file test-no-unmocked-dynamic-imports\nexport const Broken =",
            ),
            Some("bad syntax"),
            None,
        ),
    );
    run_check_with_facts(&root, None, None, &shared).unwrap();
}

#[test]
fn run_check_with_facts_executes_valid_shared_facts() {
    let root = dynamic_import_fixture();
    let facts = collect_check_facts(
        &root,
        discover_files(&root, &[]),
        CheckFactPlan {
            imports: true,
            dynamic_imports: true,
            source: true,
            ..Default::default()
        },
    );
    let aggregate = run_check_with_facts(&root, None, None, &facts).unwrap();
    let config = load_v2_config(&root, None).unwrap();
    let legacy =
        test_no_unmocked_dynamic_imports::check_with_facts(&root, &config, None, &facts).unwrap();
    assert_eq!(legacy, aggregate);
}

#[test]
fn dynamic_import_check_uses_authoritative_source_fact_for_suppression() {
    let root = dynamic_import_fixture();
    let test = root.join("tests/bad.test.mts");
    let mut facts = collect_check_facts(
        &root,
        discover_files(&root, &[]),
        CheckFactPlan {
            imports: true,
            dynamic_imports: true,
            source: true,
            ..Default::default()
        },
    );
    let physical_source = facts
        .ts
        .get(&test)
        .and_then(|file_facts| file_facts.source.as_deref())
        .expect("collected source fact for the physical fixture")
        .to_owned();
    let snapshot_source =
        format!("// no-mistakes-disable-file test-no-unmocked-dynamic-imports\n{physical_source}");
    facts.ts.insert(
        test,
        dynamic_import_test_facts(&root.join("tests/bad.test.mts"), &snapshot_source),
    );
    let config = load_v2_config(&root, None).unwrap();
    let findings =
        test_no_unmocked_dynamic_imports::check_with_facts(&root, &config, None, &facts).unwrap();
    assert!(!findings
        .iter()
        .any(|finding| finding.file == "tests/bad.test.mts"));
}

#[test]
fn run_check_with_facts_resolves_setup_mocks() {
    let root = dynamic_import_fixture();
    let test = root.join("tests/setup-good.test.mts");
    let setup = root.join("tests/setup-vitest.mts");
    let mut shared = fact_map(vec![test.clone(), setup.clone()]);
    shared.graph_plan = no_mistakes_core::codebase::ts_source::facts::TsFactPlan::imports();
    shared.ts.insert(test.clone(), dynamic_import_test_facts(&test,
        "import { expect, test } from 'vitest'\ntest('setup file mock counts', async () => { const mod = await import('@lib/setup-target.mts'); expect(mod.setupValue).toBe('mocked') })\n"));
    shared.ts.insert(setup.clone(), dynamic_import_test_facts(&setup,
        "import { vi } from 'vitest'\nvi.mock('@lib/setup-target.mts', () => ({ setupValue: 'mocked' }))\n"));
    run_check_with_facts(&root, None, None, &shared).unwrap();
}

#[test]
fn run_check_with_facts_skips_reachable_deps_with_parse_errors() {
    let root = dynamic_import_fixture();
    let test = root.join("tests/bad.test.mts");
    let files = vec![
        test.clone(),
        root.join("tests/setup-vitest.mts"),
        root.join("src/unreadable.mts"),
    ];
    let facts = collect_check_facts(
        &root,
        files,
        CheckFactPlan {
            imports: true,
            dynamic_imports: true,
            source: true,
            ..Default::default()
        },
    );
    let mut shared = fact_map(facts.files().to_vec());
    shared.ts = facts.ts;
    shared.graph_plan = facts.graph_plan;
    shared.ts.insert(test.clone(), dynamic_import_test_facts(&test,
        "import '@lib/unreadable.mts'\ntest('bad', async () => { await import('@lib/setup-target.mts') })\n"));
    run_check_with_facts(&root, None, None, &shared).unwrap();
}

#[test]
fn run_check_with_facts_uses_shared_graph_without_reachable_dep_disk_fallback() {
    let root = dynamic_import_fixture();
    let test = root.join("tests/bad.test.mts");
    let setup = root.join("tests/setup-vitest.mts");
    let mut shared = fact_map(vec![test.clone(), setup.clone()]);
    shared.graph_plan = no_mistakes_core::codebase::ts_source::facts::TsFactPlan::imports();
    shared.ts.insert(test.clone(), dynamic_import_test_facts(&test,
        "import '@lib/unreadable.mts'\ntest('bad', async () => { await import('@lib/setup-target.mts') })\n"));
    let setup_source = std::fs::read_to_string(&setup).unwrap();
    shared.ts.insert(
        setup.clone(),
        dynamic_import_test_facts(&setup, &setup_source),
    );
    assert!(run_check_with_facts(&root, None, None, &shared)
        .unwrap()
        .is_empty());
}

#[test]
fn run_check_with_facts_reports_missing_setup_fact_shapes() {
    let root = dynamic_import_fixture();
    let test = root.join("tests/setup-good.test.mts");
    let setup = root.join("tests/setup-vitest.mts");
    let mut shared = fact_map(vec![test.clone(), setup.clone()]);
    shared.graph_files = vec![test.clone(), setup.clone()];
    shared.graph_files_complete = true;
    shared.graph_plan = no_mistakes_core::codebase::ts_source::facts::TsFactPlan::imports();
    shared.ts.insert(test.clone(), dynamic_import_test_facts(&test,
        "test('setup file mock counts', async () => { await import('@lib/setup-target.mts') })\n"));
    assert!(run_check_with_facts(&root, None, None, &shared)
        .unwrap_err()
        .to_string()
        .contains("prepared graph facts are missing 1 indexable file"));
    shared
        .ts
        .insert(setup.clone(), file_facts(None, Some("bad setup"), None));
    assert!(run_check_with_facts(&root, None, None, &shared)
        .unwrap_err()
        .to_string()
        .contains("bad setup"));
    shared.ts.insert(
        setup,
        file_facts(Some("vi.mock('@lib/setup-target.mts')"), None, None),
    );
    assert!(run_check_with_facts(&root, None, None, &shared)
        .unwrap_err()
        .to_string()
        .contains("missing dynamic import facts"));
}

#[test]
fn run_check_with_facts_reports_test_file_parse_error() {
    let root = dynamic_import_fixture();
    let test = root.join("tests/bad.test.mts");
    let mut shared = fact_map(vec![test.clone()]);
    shared.graph_plan = no_mistakes_core::codebase::ts_source::facts::TsFactPlan::imports();
    shared.ts.insert(
        test,
        file_facts(Some("test('broken', () => {})"), Some("syntax error"), None),
    );
    assert!(format!(
        "{:#}",
        run_check_with_facts(&root, None, None, &shared).unwrap_err()
    )
    .contains("syntax error"));
}
