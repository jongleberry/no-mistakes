use super::ensure_registered;
use crate::diagnostics::hot_files::{with_file, FilePass};
use crate::diagnostics::{InvocationObserver, TimingKind};
use std::path::{Path, PathBuf};

#[test]
fn saved_files_report_complete_parse_extraction_and_finalization() {
    use crate::codebase::ts_source::facts::{
        collect_ts_facts_with_context, TsFactContext, TsFactPlan,
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/parser-count/parallel-dedup");
    let fixture = crate::test_support::materialize_saved_fixture(&root);
    let root = fixture.path();
    let files = [root.join("valid.mts"), root.join("syntax-error.mts")];
    ensure_registered();
    let observer = InvocationObserver::new(true);
    crate::diagnostics::with_observer(Some(observer.clone()), || {
        let facts =
            collect_ts_facts_with_context(&files, TsFactPlan::imports(), &TsFactContext::new(root));
        assert_eq!(facts.len(), 2);
    });
    let rows = observer.hot_file_snapshot();
    for pass in [
        FilePass::Parse,
        FilePass::ValueFlowExtract,
        FilePass::ValueFlowFinalize,
    ] {
        assert_eq!(
            rows.iter().filter(|row| row.pass == pass).count(),
            2,
            "{pass:?}: {rows:?}"
        );
    }
    assert!(rows
        .iter()
        .filter(|row| row.pass == FilePass::Parse)
        .all(|entry| entry.units > 0));
}

#[test]
fn real_file_work_times_fit_the_parallel_phase_wall_budget() {
    let saved =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/diagnostics/physical-parse");
    let fixture = crate::test_support::materialize_saved_fixture(&saved);
    let inputs = ["types.d.ts", "value.ts", "view.tsx"].map(|name| {
        let path = fixture.path().join(name);
        let source = std::fs::read_to_string(&path).unwrap();
        (name, path, source)
    });
    for jobs in [1, 4] {
        let observer = InvocationObserver::new(true);
        crate::ast::begin_parse_count(fixture.path());
        let (_, wall) = observer.measure("parse", TimingKind::Serial, || {
            rayon::ThreadPoolBuilder::new()
                .num_threads(jobs)
                .build()
                .unwrap()
                .install(|| {
                    crate::diagnostics::with_observer(Some(observer.clone()), || {
                        let paths = inputs
                            .iter()
                            .map(|(_, path, _)| path.clone())
                            .collect::<Vec<_>>();
                        let facts =
                            crate::codebase::ts_source::facts::collect_ts_facts_with_context(
                                &paths,
                                crate::codebase::ts_source::facts::TsFactPlan::imports(),
                                &crate::codebase::ts_source::facts::TsFactContext::new(
                                    fixture.path(),
                                ),
                            );
                        assert_eq!(facts.len(), inputs.len());
                    });
                });
        });
        let counts = crate::ast::finish_parse_count(fixture.path());
        let rows = observer.hot_file_snapshot();
        let rows = rows
            .into_iter()
            .filter(|row| row.pass == FilePass::Parse)
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), inputs.len());
        for (name, path, source) in &inputs {
            assert_eq!(counts.get(path), Some(&1));
            let expected_suffix = format!("/{name}");
            let row = rows
                .iter()
                .find(|row| {
                    Path::new(&row.path) == path
                        && row.path.ends_with(&expected_suffix)
                        && !row.path.contains('\\')
                })
                .unwrap();
            assert_eq!(row.units, source.len() as u64);
            assert!(row.duration_ms > 0.0);
        }
        let sum_ms = rows.iter().map(|row| row.duration_ms).sum::<f64>();
        assert!(sum_ms <= wall.as_secs_f64() * 1000.0 * jobs as f64);
    }
}

#[test]
fn syntax_only_parse_is_recorded_unless_complete_file_work_owns_it() {
    ensure_registered();
    let observer = InvocationObserver::new(true);
    crate::diagnostics::with_observer(Some(observer.clone()), || {
        let path = Path::new("file.ts");
        let source = "export const value = 1";
        let parse = || {
            let allocator = oxc_allocator::Allocator::default();
            let parsed = crate::ast::parse(path, &allocator, source, oxc_span::SourceType::ts());
            assert!(parsed.diagnostics.is_empty());
        };
        with_file(path, parse);
        assert!(observer.hot_file_snapshot().is_empty());
        parse();
        let rows = observer.hot_file_snapshot();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].pass, FilePass::Parse);
        assert_eq!(rows[0].units, source.len() as u64);
    });
}
