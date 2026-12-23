use super::super::fact_reads::{depth_zero_module_load, window_loads_module};
use no_mistakes_ts_facts::extract::extract_import_facts_from_program_with_source_and_demands;
use no_mistakes_ts_facts::extract::ImportFacts;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

use no_mistakes_ts_facts::extract::ValueCall;
use no_mistakes_ts_facts::extract::{ImportKind, ValueExpression};
use std::sync::Arc;

fn missing_static_load_gap(ts: &ImportFacts, source: &str, relative: &str) -> Option<String> {
    use super::{missing_static_load_gap, LoadFacts};
    missing_static_load_gap(
        LoadFacts {
            namespaces: &ts.namespaces,
            value_flow: &ts.value_flow,
            imports: &ts.imports,
        },
        source,
        relative,
    )
}

const LOADS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-cases/rules/postgres-sql-fragment-escape/fixtures/created-require/loads.mts"
));
const DYNAMIC: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-cases/rules/postgres-sql-fragment-escape/fixtures/created-require/dynamic.mts"
));

const FACTORIES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-cases/rules/postgres-sql-fragment-escape/fixtures/created-require/factories.mts"
));
const CJS_FACTORIES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-cases/rules/postgres-sql-fragment-escape/fixtures/created-require/cjs-factories.cjs"
));
const CJS_DYNAMIC: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-cases/rules/postgres-sql-fragment-escape/fixtures/created-require/cjs-dynamic.cjs"
));

fn extracted_with_path(source: &str, path: &str) -> ImportFacts {
    let allocator = Allocator::default();
    let parsed = Parser::new(
        &allocator,
        source,
        SourceType::from_path(path).expect("source type"),
    )
    .parse();
    assert!(
        parsed.diagnostics.is_empty(),
        "parse errors: {:#?}",
        parsed.diagnostics
    );
    extract_import_facts_from_program_with_source_and_demands(
        &parsed.program,
        source,
        false,
        false,
        true,
    )
}

fn extracted(source: &str) -> ImportFacts {
    extracted_with_path(source, "created.mts")
}

#[test]
fn a_literal_created_require_is_not_a_static_load_gap() {
    let ts = extracted(LOADS);
    assert_eq!(
        missing_static_load_gap(&ts, LOADS, "loads.mts"),
        None,
        "{:?}",
        ts.namespaces.literal_import_spans
    );
}

#[test]
fn a_dynamic_created_require_stays_a_static_load_gap() {
    let ts = extracted(DYNAMIC);
    let gap = missing_static_load_gap(&ts, DYNAMIC, "dynamic.mts");
    assert!(
        gap.as_deref()
            .is_some_and(|message| message.contains("no recorded specifier")),
        "{gap:?}"
    );
}

#[test]
fn recorded_loads_use_the_call_offset_for_named_callees() {
    let ts = extracted(FACTORIES);
    assert_eq!(
        ts.namespaces.literal_require_resolve_offsets,
        vec![FACTORIES.find("again.resolve(").unwrap() as u32]
    );
    for (callee, specifier) in [
        ("load(", "../widget.cjs"),
        ("again.resolve(", "../item.cjs"),
    ] {
        let start = FACTORIES.find(callee).expect("fixture call");
        let window = FACTORIES[start..].lines().next().expect("fixture line");
        assert_eq!(
            window_loads_module(&ts.namespaces, window, start as u32),
            callee == "load("
        );
        assert_eq!(
            depth_zero_module_load(&ts.namespaces, window, start as u32)
                .map(|(specifier, _)| specifier),
            (callee == "load(").then(|| specifier.to_string())
        );
    }
}

#[test]
fn cjs_created_require_records_literals_and_flags_computed_loads() {
    let literal = extracted_with_path(CJS_FACTORIES, "cjs-factories.cjs");
    assert_eq!(
        missing_static_load_gap(&literal, CJS_FACTORIES, "cjs-factories.cjs"),
        None,
        "{:?}",
        literal.namespaces.literal_import_spans
    );
    let dynamic = extracted_with_path(CJS_DYNAMIC, "cjs-dynamic.cjs");
    let gap = missing_static_load_gap(&dynamic, CJS_DYNAMIC, "cjs-dynamic.cjs");
    assert!(
        gap.as_deref()
            .is_some_and(|message| message.contains("no recorded specifier")),
        "{gap:?}"
    );
}

#[test]
fn unclosed_outer_paren_falls_back_to_depth_tracking() {
    let source = "outer(inner(1), require('./columns')";
    let mut ts = ImportFacts::default();
    ts.value_flow
        .calls
        .push(call(0, source.len() as u32, named("outer"), Vec::new()));
    let inner_start = source.find("inner(").unwrap() as u32;
    let inner_end = inner_start + "inner(1)".len() as u32;
    ts.value_flow
        .calls
        .push(call(inner_start, inner_end, named("inner"), Vec::new()));
    assert_eq!(missing_static_load_gap(&ts, source, "unclosed.ts"), None);
}

#[test]
fn nested_and_chained_calls_detect_innermost_miss_without_quadratic_rescan() {
    let depth = 400usize;
    let mut source = String::new();
    let mut starts = Vec::with_capacity(depth + 1);
    for _ in 0..depth {
        starts.push(source.len());
        source.push_str("wrap(");
    }
    let req_start = source.len();
    source.push_str("require('./columns')");
    let req_end = source.len();
    for _ in 0..depth {
        source.push(')');
    }
    let mut ts = ImportFacts::default();
    for (idx, start) in starts.into_iter().enumerate() {
        let end = source.len() - idx;
        ts.value_flow
            .calls
            .push(call(start as u32, end as u32, named("wrap"), Vec::new()));
    }
    ts.value_flow.calls.push(call(
        req_start as u32,
        req_end as u32,
        named("require"),
        vec![ValueExpression::Unknown],
    ));
    assert!(
        missing_static_load_gap(&ts, &source, "nested.ts").is_some(),
        "innermost unrecorded require must still be detected"
    );
    ts.namespaces.literal_import_spans.push((
        req_start as u32,
        "./columns".to_string(),
        ImportKind::Require,
    ));
    assert_eq!(missing_static_load_gap(&ts, &source, "nested.ts"), None);
}

fn named(name: &str) -> ValueExpression {
    ValueExpression::Named {
        name: name.to_string(),
        scope: None,
        offset: 0,
        context: None,
    }
}

fn call(
    offset: u32,
    end: u32,
    callee: ValueExpression,
    arguments: Vec<ValueExpression>,
) -> std::sync::Arc<ValueCall> {
    std::sync::Arc::new(ValueCall {
        offset,
        end,
        source_callee: String::new(),
        context: None,
        callee,
        arguments: Arc::new(arguments),
        last_argument_literal: false,
        bound: false,
        spread_at: None,
        once: false,
        repeated: false,
    })
}
