use super::{batch_report_from_prepared_facts, PreparedResolveCheckResolution};
use crate::codebase::queries::shared::resolve_targets;
use crate::codebase::ts_source::facts::{TsFactMap, TsFactPlan, TsFileFacts};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn derived_resolve_check_propagates_prepared_fact_failures() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/queries/fixture");
    let target = resolve_targets(&[PathBuf::from("consumer.ts")], Some(&root), None)
        .unwrap()
        .remove(0);
    let cases = [
        (
            TsFileFacts {
                operational_error: Some("failed to read consumer.ts".to_string()),
                ..TsFileFacts::default()
            },
            "failed to read consumer.ts",
        ),
        (
            TsFileFacts {
                parse_error: Some("parser panicked".to_string()),
                fatal_parse_error: true,
                ..TsFileFacts::default()
            },
            "parser panicked",
        ),
        (
            TsFileFacts {
                fatal_parse_error: true,
                ..TsFileFacts::default()
            },
            "parser panicked without a diagnostic",
        ),
    ];
    for (file_facts, expected) in cases {
        let facts = TsFactMap::from([(target.abs_file.clone(), file_facts)]);
        let error = batch_report_from_prepared_facts(
            &target.root,
            [target.abs_file.clone()],
            &facts,
            PreparedResolveCheckResolution {
                visible: target.visible_files(),
                source_store: &target.sources,
                explicit_tsconfig: None,
                session: &target.session,
                workspace: &target.session.workspace(&target.root),
                generated_sources: &[],
            },
        )
        .err()
        .expect("prepared fact failure must abort the report");
        assert!(error.to_string().contains(expected), "{error:#}");
    }
    let error = batch_report_from_prepared_facts(
        &target.root,
        [target.abs_file.clone()],
        &TsFactMap::default(),
        PreparedResolveCheckResolution {
            visible: target.visible_files(),
            source_store: &target.sources,
            explicit_tsconfig: None,
            session: &target.session,
            workspace: &target.session.workspace(&target.root),
            generated_sources: &[],
        },
    )
    .err()
    .expect("missing prepared facts must abort instead of rereading or parsing");
    assert!(error.to_string().contains("missing prepared facts"));
}

#[test]
fn prepared_batch_reuses_one_resolver_cache_for_one_tsconfig() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/queries/fixture");
    let targets = resolve_targets(
        &[
            PathBuf::from("consumer.ts"),
            PathBuf::from("consumer.test.ts"),
        ],
        Some(&root),
        None,
    )
    .unwrap();
    let files = targets
        .iter()
        .map(|target| target.abs_file.clone())
        .collect::<Vec<_>>();
    let facts = crate::codebase::ts_source::facts::collect_ts_facts(
        &files,
        crate::codebase::ts_source::facts::TsFactPlan::imports(),
    );
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let session = crate::codebase::analysis_session::AnalysisSession::new(Some(observer.clone()));
    batch_report_from_prepared_facts(
        &root,
        files,
        &facts,
        PreparedResolveCheckResolution {
            visible: targets[0].visible_files(),
            source_store: &targets[0].sources,
            explicit_tsconfig: None,
            session: &session,
            workspace: &session.workspace(&root),
            generated_sources: &[],
        },
    )
    .unwrap();

    assert_eq!(
        observer.snapshot().work["resolver.scope_cache_requests"],
        1,
        "one effective tsconfig must request one session resolver cache"
    );
}

#[test]
fn prepared_batch_keeps_distinct_nearest_visible_tsconfig_scopes() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/tsconfig/workspace-resolution")
        .canonicalize()
        .unwrap();
    let files = vec![
        root.join("apps/web/src/entry.ts"),
        root.join("apps/web/tests/entry.test.ts"),
        root.join("packages/base-owner/src/value.ts"),
    ];
    let visible_paths = crate::codebase::ts_source::discover_visible_paths(&root);
    let visible = visible_paths
        .iter()
        .cloned()
        .collect::<crate::fx::PathSet>();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&visible_paths)));
    let facts = TsFactMap::from_iter_with_plan(
        files
            .iter()
            .cloned()
            .map(|file| (file, TsFileFacts::default())),
        TsFactPlan::imports(),
    );
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let session = crate::codebase::analysis_session::AnalysisSession::new(Some(observer.clone()));

    let report = batch_report_from_prepared_facts(
        &root,
        files,
        &facts,
        PreparedResolveCheckResolution {
            visible: &visible,
            source_store: &sources,
            explicit_tsconfig: None,
            session: &session,
            workspace: &session.workspace(&root),
            generated_sources: &[],
        },
    )
    .unwrap();

    assert_eq!(report.results.len(), 3);
    assert_eq!(
        observer.snapshot().work["resolver.scope_cache_requests"],
        2,
        "the two web files share their nearest visible config while the package file uses its own"
    );
}

#[test]
fn import_equals_reports_external_references_in_both_resolve_checks() {
    assert_import_equals(
        "entry.ts",
        &["./missing"],
        &[
            ("./lantern.js", "require", Some("lantern.ts")),
            ("./shade", "type", Some("shade.d.ts")),
            ("./missing", "require", None),
        ],
    );
    assert_import_equals(
        "erased.cts",
        &[],
        &[
            ("./shade", "require", Some("shade.d.ts")),
            ("prism", "type", Some("packages/prism/night.d.cts")),
            ("prism/color", "type", Some("packages/prism/ink.d.ts")),
        ],
    );
}

#[test]
fn import_equals_alias_demand_and_versioned_types() {
    assert_import_equals(
        "local.cts",
        &[],
        &[("./shade", "require", Some("shade.d.ts"))],
    );
    assert_import_equals("runtime.cts", &["./shade"], &[("./shade", "require", None)]);
    assert_import_equals(
        "version.cts",
        &[],
        &[("agate/color", "type", Some("packages/agate/v6/color.d.ts"))],
    );
}

#[test]
fn import_equals_namespace_and_unknown_compiler_version() {
    assert_import_equals(
        "namespace.cts",
        &[],
        &[("./shade", "require", Some("shade.d.ts"))],
    );
    assert_import_equals(
        "uncertain.cts",
        &[],
        &[
            ("frazil/frost", "type", None),
            ("frazil/mist", "require", None),
        ],
    );
}

#[test]
fn import_equals_exported_alias_needs_symbol_information() {
    for file in ["ambient.cts", "type-clause.cts"] {
        assert_import_equals(file, &[], &[("./shade", "require", Some("shade.d.ts"))]);
    }
    assert_import_equals(
        "cloud/ambient.ts",
        &[],
        &[("prism", "require", Some("packages/prism/night.d.cts"))],
    );
    for file in [
        "exported.cts",
        "exported-value.cts",
        "exported-clause.cts",
        "exported-default.cts",
        "exported-assignment.cts",
    ] {
        assert_import_equals(file, &[], &[("./shade", "require", None)]);
    }
}

fn assert_import_equals(file: &str, missing: &[&str], expected: &[(&str, &str, Option<&str>)]) {
    use super::super::super::{compute, ResolveCheckArgs};

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/resolve-import-equals/fixture")
        .canonicalize()
        .unwrap();
    let args = ResolveCheckArgs {
        files: vec![PathBuf::from(file)],
        root: Some(root.clone()),
        tsconfig: None,
        format: None,
        json: true,
    };
    let direct = compute(&args).unwrap();
    let targets = resolve_targets(&args.files, Some(&root), None).unwrap();
    let target = &targets[0];
    let facts = crate::codebase::queries::reverse::collect_target_import_facts(target, &targets);
    let prepared = batch_report_from_prepared_facts(
        &root,
        [target.abs_file.clone()],
        &facts,
        PreparedResolveCheckResolution {
            visible: target.visible_files(),
            source_store: &target.sources,
            explicit_tsconfig: None,
            session: &target.session,
            workspace: &target.session.workspace(&root),
            generated_sources: &[],
        },
    )
    .unwrap();

    assert_eq!(direct.all_resolve, missing.is_empty());
    assert_eq!(direct.unresolved, missing);
    let rows = direct
        .imports
        .iter()
        .map(|row| (row.specifier.as_str(), row.kind, row.resolved.as_deref()))
        .collect::<Vec<_>>();
    assert_eq!(rows, expected);
    if file.starts_with("exported") {
        assert_eq!(direct.unknown_version_imports().count(), 0);
        assert_eq!(
            serde_json::to_value(&direct.imports[0]).unwrap()["status"],
            "unknown"
        );
    }
    if file == "uncertain.cts" {
        assert_eq!(direct.unknown_version_imports().count(), 2);
        assert!(direct
            .imports
            .iter()
            .all(|row| row.status == super::super::super::Status::Unknown));
    }
    assert_eq!(
        serde_json::to_value(prepared.results).unwrap(),
        serde_json::json!([direct])
    );
}
