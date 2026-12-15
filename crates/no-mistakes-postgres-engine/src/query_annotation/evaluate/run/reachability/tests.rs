#![expect(
    clippy::disallowed_methods,
    reason = "Deadline and instrumentation tests require a real monotonic clock."
)]
mod all_exported;
mod reference;
use super::{
    export_reachable_globals, shadowed, value_reaches, visits, BTreeMap, BTreeSet,
    ExportReachability, Expr, Function,
};
use crate::{query_annotation, EmbeddedSqlOptions};
use reference::exported_reaches;
use std::path::PathBuf;

fn prepared_fixture(name: &str) -> query_annotation::QueryAnnotationFileFacts {
    prepared_fixture_with_exports(name).0
}

fn prepared_fixture_with_exports(
    name: &str,
) -> (query_annotation::QueryAnnotationFileFacts, Vec<String>) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/executed-source")
        .join(name);
    let source = std::fs::read_to_string(&path).unwrap();
    no_mistakes_ts_facts::ast::with_program(&path, &source, |program, _| {
        let facts = query_annotation::collect(
            program,
            &source,
            &EmbeddedSqlOptions::configured("@example/db", &[]),
        );
        let exports = no_mistakes_ts_facts::extract::extract_import_facts_from_program_with_source(
            program, &source,
        )
        .exported_bindings
        .into_iter()
        .filter(|binding| binding.specifier.is_none())
        .map(|binding| binding.local)
        .collect();
        (facts, exports)
    })
    .unwrap()
}

#[test]
fn shared_export_cycle_visits_each_global_once() {
    let (facts, exports) = prepared_fixture_with_exports("export-reachability-shared-cycle.ts");
    visits::reset();
    let reachable = export_reachable_globals(&facts.globals, exports.iter().map(String::as_str));
    assert_eq!(
        facts
            .globals
            .keys()
            .filter(|name| reachable.contains(name.as_str()))
            .count(),
        68
    );
    assert_eq!(visits::count(), 68);
    assert!(export_reachable_globals(&facts.globals, ["directShadow"]).contains("leaf"));
    assert!(export_reachable_globals(&facts.globals, ["globalScopeReset"]).contains("leaf"));
    assert!(!export_reachable_globals(&facts.globals, ["nestedScope"]).contains("leaf"));
}

#[test]
fn union_matches_every_historical_export_target_pair() {
    for fixture in [
        "export-reachability-shared-cycle.ts",
        "export-reachability-single-export.ts",
        "export-reachability-all-exported-cycle.ts",
        "control-flow-returned-entrypoint-wrappers.ts",
        "control-flow-returned-entrypoint-static-branches.ts",
    ] {
        let (facts, exports) = prepared_fixture_with_exports(fixture);
        let union = export_reachable_globals(&facts.globals, exports.iter().map(String::as_str));
        for target in facts.globals.keys().map(String::as_str) {
            assert_eq!(
                union.contains(target),
                exports.iter().any(|exported| exported_reaches(
                    &facts.globals,
                    exported,
                    target,
                    &mut BTreeSet::new(),
                )),
                "{fixture}: all local exports -> {target}"
            );
        }
        for exported in facts.globals.keys() {
            let reachable = export_reachable_globals(&facts.globals, [exported.as_str()]);
            for target in facts.globals.keys().map(String::as_str) {
                assert_eq!(
                    reachable.contains(target),
                    exported_reaches(&facts.globals, exported, target, &mut BTreeSet::new()),
                    "{fixture}: {exported} -> {target}"
                );
            }
        }
    }
}

// Fresh traversal state each iteration, prepared physical fixture shared by both algorithms.
#[test]
#[ignore = "focused matched performance measurement"]
fn measure_export_reachability() {
    for (fixture, expected) in [
        ("export-reachability-shared-cycle.ts", 68),
        ("export-reachability-single-export.ts", 1),
    ] {
        let facts = prepared_fixture(fixture);
        let exports: Vec<_> = facts
            .globals
            .keys()
            .filter(|name| name.starts_with("entry"))
            .map(String::as_str)
            .collect();
        let iterations = if expected == 1 { 100_000 } else { 100 };
        for optimized in [false, true, true, false] {
            let start = std::time::Instant::now();
            for _ in 0..iterations {
                let globals = std::hint::black_box(&facts.globals);
                let exports = std::hint::black_box(exports.as_slice());
                let selected = if optimized {
                    let reachable = export_reachable_globals(globals, exports.iter().copied());
                    globals
                        .keys()
                        .filter(|name| reachable.contains(name.as_str()))
                        .count()
                } else {
                    globals
                        .keys()
                        .map(String::as_str)
                        .filter(|target| {
                            exports.iter().any(|exported| {
                                exported_reaches(globals, exported, target, &mut BTreeSet::new())
                            })
                        })
                        .count()
                };
                assert_eq!(std::hint::black_box(selected), expected);
            }
            eprintln!(
                "fixture={fixture}, optimized={optimized}, iterations={iterations}, elapsed={:?}",
                start.elapsed()
            );
        }
    }
}

fn wrapper_reaches<'a>(
    globals: &'a BTreeMap<String, Expr>,
    value: &'a Expr,
    target: &str,
    reachable: &mut BTreeSet<&'a str>,
    scopes: &[&Function],
) -> bool {
    value_reaches(globals, value, reachable, scopes);
    reachable.contains(target)
}

#[test]
fn fully_exported_globals_need_no_expression_traversal() {
    let facts = prepared_fixture("export-reachability-single-export.ts");
    assert_eq!(facts.globals.len(), 1);
    visits::reset();
    let reachable = export_reachable_globals(&facts.globals, ["entry", "entry"]);
    assert!(matches!(reachable, ExportReachability::All));
    assert_eq!(visits::count(), 0);
}

#[test]
fn empty_and_unexported_single_globals_need_no_expression_traversal() {
    visits::reset();
    assert!(matches!(
        export_reachable_globals(&BTreeMap::new(), []),
        ExportReachability::All
    ));
    let facts = prepared_fixture("export-reachability-single-export.ts");
    let selected = export_reachable_globals(&facts.globals, ["missing"]);
    assert!(!selected.contains("entry"));
    assert_eq!(visits::count(), 0);
}

include!("wrappers.inc.rs");
