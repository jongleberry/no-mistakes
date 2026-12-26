use super::perf_tests::{args, context, prepare_reverse_files, rels, repository};
use crate::cli::Format;
use crate::codebase::dependencies::{collect_and_filter_entries_shared, Direction};
use crate::codebase::queries::importers::{run_json, ImportersArgs};
use crate::codebase::ts_resolver::TsConfigDiagnosticKind;
use crate::codebase::ts_source::facts::{
    collect_ts_facts_with_context_sources_and_session, TsFactContext, TsFactPlan,
};
use std::path::PathBuf;

#[test]
fn active_skipped_tsconfig_follows_alias_and_counts_build_output_once() {
    let (_copy, root) = repository("skipped-prefilter-tsconfig-scope-active");
    let (mut shared, observer) = context(&root);
    let result = collect_and_filter_entries_shared(
        &args(&root, "fixtures/demo-app/unused.ts"),
        Direction::Dependents,
        &root,
        &mut shared,
    )
    .unwrap();
    assert_eq!(
        rels(&root, &result),
        vec!["fixtures/demo-app/helper.ts", "src/aliased/uses-fixture.ts"]
    );
    assert!(result
        .diagnostics
        .iter()
        .any(|d| d.kind == TsConfigDiagnosticKind::BuildOutputImportsSkipped
            && d.detail.starts_with("1 import ")));
    let work = observer.snapshot().work;
    assert_eq!(work["graph.skipped_tier_builds"], 1);
    assert_eq!(work["graph.skipped_candidate_scans"], 1);
    assert_eq!(work["graph.skipped_files_admitted"], 1);

    let (mut files, catalog, workspace, sources, facts, observer, session) =
        prepare_reverse_files(&root);
    let ordinary_count = files.indexable().len() as u64;
    let tsconfig = catalog.config_for(&root.join("src/core.ts"));
    let candidates = files.collect_skipped_import_candidate_files(
        &super::SkippedImportProbe {
            tsconfig,
            tsconfig_catalog: Some(&catalog),
            workspace: &workspace,
            import_resolution_cache: None,
            session: &session,
        },
        &facts,
    );
    files.apply_filesystem_config(&[], false);
    let plan = TsFactPlan::imports_and_symbols();
    let admitted = files
        .admit_skipped_imports_from_candidates(
            candidates,
            super::SkippedImportProbe {
                tsconfig,
                tsconfig_catalog: Some(&catalog),
                workspace: &workspace,
                import_resolution_cache: None,
                session: &session,
            },
            &facts,
            |paths| {
                collect_ts_facts_with_context_sources_and_session(
                    &session,
                    paths,
                    plan,
                    &TsFactContext::default(),
                    &sources,
                )
            },
        )
        .unwrap();
    assert_eq!(admitted.as_ref().map(|map| map.len()), Some(2));
    let work = observer.snapshot().work;
    assert_eq!(work["graph.skipped_tier_builds"], 1);
    assert!(
        work["graph.skipped_import_probes"] < ordinary_count * 2,
        "{work:?} (ordinary={ordinary_count})"
    );

    let json: serde_json::Value = serde_json::from_str(
        &run_json(ImportersArgs {
            file: PathBuf::from("src/core.ts"),
            tests: false,
            root: Some(root.clone()),
            tsconfig: None,
            format: Some(Format::Json),
            json: true,
        })
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        json["directImporters"],
        serde_json::json!(["src/consumer.ts"])
    );
    assert_eq!(json["partial"], true);
    assert_eq!(
        json["incompleteFiles"][0]["reason"],
        "build-output-imports-skipped"
    );
}

#[test]
fn unused_fixtures_keep_only_possible_build_output_importers() {
    let (_copy, root) = repository("skipped-build-importers");
    let (mut shared, observer) = context(&root);
    let result = collect_and_filter_entries_shared(
        &args(&root, "src/core.ts"),
        Direction::Dependents,
        &root,
        &mut shared,
    )
    .unwrap();
    assert_eq!(rels(&root, &result), vec!["src/consumer.ts"]);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].kind,
        TsConfigDiagnosticKind::BuildOutputImportsSkipped
    );
    assert_eq!(
        shared.graph_files.build_output_importers(),
        [root.join("src/report.ts")]
    );
    let work = observer.snapshot().work;
    assert!(!work.contains_key("graph.skipped_tier_builds"));
    assert!(!work.contains_key("graph.skipped_files_admitted"));
}
