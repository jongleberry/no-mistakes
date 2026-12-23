//! Set up the flow analyzer for one program.
use super::flow::Analyzer;
use super::handle_flow::HandleMode;
use super::helpers::collect_imports;
use super::EmbeddedExplainRollback;
use crate::embedded::EmbeddedSqlCall;
use crate::fx::FxHashMap;
use oxc_ast::ast::Program;

pub(super) fn analyze_program(
    program: &Program<'_>,
    call_map: &FxHashMap<(u32, u32), &EmbeddedSqlCall>,
) -> Vec<EmbeddedExplainRollback> {
    let mut analyzer = analyzer(program, call_map, None);
    analyzer.analyze_body(&program.body, None);
    let mut out: Vec<_> = analyzer.results.into_values().collect();
    out.sort_by_key(|item| item.call_span);
    out
}

pub(super) fn analyzer<'a>(
    program: &Program<'_>,
    call_map: &'a FxHashMap<(u32, u32), &'a EmbeddedSqlCall>,
    handles: Option<HandleMode<'a>>,
) -> Analyzer<'a> {
    let (imports, top_scope, next_id) = collect_imports(program);
    Analyzer {
        call_map,
        imports,
        scopes: vec![top_scope],
        next_id,
        results: FxHashMap::default(),
        active_helper: None,
        recorded_in_fn: FxHashMap::default(),
        handles,
    }
}
