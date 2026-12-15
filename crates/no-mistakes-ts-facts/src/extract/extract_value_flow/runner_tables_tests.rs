use super::*;
use crate::fx::fx_set;
use oxc_ast_visit::Visit;

fn collect(file: &str) -> ImportCollector {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/typescript-module-facts/runner-table-escapes")
        .join(file);
    let source = std::fs::read_to_string(path).unwrap();
    let allocator = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&allocator, &source, oxc_span::SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let mut collector = ImportCollector {
        collect_value_flow: true,
        collect_call_eligibility: true,
        local_stack: vec![fx_set()],
        type_local_stack: vec![fx_set()],
        lexical_scope_ids: vec![0],
        next_lexical_scope_id: 1,
        ..Default::default()
    };
    collector.lexical_scope_parents.insert(0, None);
    crate::extract::predeclare_program_value_bindings(&mut collector, &parsed.program);
    collector.visit_program(&parsed.program);
    collector
}

#[test]
fn unrelated_references_allocate_no_escape_names() {
    let collector = collect("plain.mts");
    assert_eq!(collector.receiver_escapes.runner_tables.escaped.len(), 0);
}

#[test]
fn early_escapes_exclude_tables_and_arrays_but_shadowed_reads_do_not() {
    let mut collector = collect("dispatch.mts");
    let data = &collector.receiver_escapes.runner_tables;
    assert!(data.escaped.contains("unsafe"));
    assert!(data.escaped.contains("leaked"));
    assert!(!data.escaped.contains("safe"));
    assert!(!data.escaped.contains("items"));
    collector.finish_runner_tables();
    assert_eq!(collector.value_flow.for_of.runner_dispatches.len(), 1);
}
