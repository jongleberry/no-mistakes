//! Per-file extractor orchestrator for `react-no-shared-pending-id`.

mod bodies;
mod expr;
mod finish;
mod handler;
mod jsx;
mod module;
mod state;

use super::facts::{FilePendingFacts, UnitFacts};
use module::{collect_react_hooks, read_module, TopUnit};
use oxc_ast::ast::{ArrowFunctionBody, FormalParameter, Program, Statement};
use oxc_semantic::{Semantic, SemanticBuilder};
use state::{collect_props, collect_unit_bindings, UnitScope};

pub(super) fn collect(
    source: &str,
    program: &Program<'_>,
    semantic: Option<&Semantic<'_>>,
) -> FilePendingFacts {
    let mut facts = FilePendingFacts::default();
    let units: Vec<TopUnit<'_>> = program
        .body
        .iter()
        .flat_map(|stmt| read_module(stmt, &mut facts))
        .collect();
    if units.is_empty() {
        return facts;
    }
    let needs_semantic = program.source_type.is_jsx()
        || source.contains("useState")
        || source.contains("export")
        || source.contains("async");
    if !needs_semantic {
        return facts;
    }
    let built = semantic
        .is_none()
        .then(|| SemanticBuilder::new().build(program).semantic);
    let Some(semantic) = semantic.or(built.as_ref()) else {
        return facts;
    };
    let scoping = semantic.scoping();
    let react = collect_react_hooks(&program.body);

    for top in units {
        let (name, params, stmts, is_async, expression) = match top {
            TopUnit::Function { name, func } => {
                let Some(body) = &func.body else {
                    continue;
                };
                (
                    name,
                    func.params.items.as_slice(),
                    body.statements.as_slice(),
                    func.r#async,
                    None,
                )
            }
            TopUnit::Arrow { name, arrow } => {
                let stmts = match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => body.statements.as_slice(),
                    _ => &[],
                };
                (
                    name,
                    arrow.params.items.as_slice(),
                    stmts,
                    arrow.r#async,
                    arrow.body.as_expression(),
                )
            }
        };
        if is_async {
            facts
                .read_only_fns
                .insert(name, finish::is_read_only_async_body(stmts, scoping));
            continue;
        }
        let unit = extract_unit(&name, params, stmts, expression, &react, scoping, &facts);
        facts.units.insert(name, unit);
    }
    finish::finish_lines(source, &mut facts);
    facts
}

fn extract_unit(
    name: &str,
    params: &[FormalParameter<'_>],
    stmts: &[Statement<'_>],
    expression: Option<&oxc_ast::ast::Expression<'_>>,
    react: &module::ReactHooks,
    scoping: &oxc_semantic::Scoping,
    file_facts: &FilePendingFacts,
) -> UnitFacts {
    let mut unit = UnitFacts {
        name: name.to_owned(),
        ..Default::default()
    };
    let mut scope = UnitScope::default();
    collect_props(params, &mut scope);
    collect_unit_bindings(stmts, react, scoping, file_facts, &mut unit, &mut scope);

    for stmt in stmts {
        for (binding, h_params, h_stmts, h_start) in
            bodies::top_handler_bodies(stmt, react, scoping)
        {
            if let Some(&h_idx) = scope.handler_syms.get(&binding) {
                let h = handler::analyze_handler(
                    h_params, h_stmts, h_start, &scope, scoping, file_facts, &mut unit,
                );
                unit.handlers[h_idx] = h;
            }
        }
    }

    for state_id in handler::is_collection_usage(stmts, &scope, scoping) {
        if let Some(st) = unit.states.get_mut(state_id) {
            st.used_as_collection = true;
        }
    }

    finish::collect_hook_returns(stmts, &scope, scoping, &mut unit);

    jsx::scan_jsx(stmts, expression, &scope, scoping, file_facts, &mut unit);
    unit
}
