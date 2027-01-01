//! Per-file extractor orchestrator for `react-no-shared-pending-id`.

mod expr;
mod finish;
mod handler;
mod jsx;
mod module;
mod state;

use super::facts::{FilePendingFacts, UnitFacts};
use module::{collect_react_hooks, read_module, TopUnit};
use oxc_ast::ast::{
    ArrowFunctionBody, Declaration, Expression, FormalParameter, Program, Statement,
};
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
        .filter_map(|stmt| read_module(stmt, &mut facts))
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
        let (name, params, stmts, is_async) = match top {
            TopUnit::Function { name, func } => {
                let Some(body) = &func.body else {
                    continue;
                };
                (
                    name,
                    func.params.items.as_slice(),
                    body.statements.as_slice(),
                    func.r#async,
                )
            }
            TopUnit::Arrow { name, arrow } => {
                let ArrowFunctionBody::FunctionBody(body) = &arrow.body else {
                    continue;
                };
                (
                    name,
                    arrow.params.items.as_slice(),
                    body.statements.as_slice(),
                    arrow.r#async,
                )
            }
        };
        if is_async {
            facts
                .read_only_fns
                .insert(name, finish::is_read_only_async_body(stmts));
            continue;
        }
        let unit = extract_unit(&name, params, stmts, &react, scoping, &facts);
        facts.units.insert(name, unit);
    }
    finish::finish_lines(source, &mut facts);
    facts
}

fn extract_unit(
    name: &str,
    params: &[FormalParameter<'_>],
    stmts: &[Statement<'_>],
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

    let mut h_idx = 0usize;
    for stmt in stmts {
        for (h_params, h_stmts, h_start) in top_handler_bodies(stmt, react, scoping) {
            if h_idx < unit.handlers.len() {
                let h = handler::analyze_handler(
                    h_params, h_stmts, h_start, &scope, scoping, file_facts, &mut unit,
                );
                unit.handlers[h_idx] = h;
                h_idx += 1;
            }
        }
    }

    for state_id in handler::is_collection_usage(stmts, &scope, scoping) {
        if let Some(st) = unit.states.get_mut(state_id) {
            st.used_as_collection = true;
        }
    }

    if !unit.states.is_empty() || !unit.hook_calls.is_empty() {
        finish::collect_hook_returns(stmts, &scope, scoping, &mut unit);
        unit.is_hook = !unit.returns.is_empty();
    }

    jsx::scan_jsx(stmts, &scope, scoping, file_facts, &mut unit);
    unit
}

type HandlerSlice<'a> = (&'a [FormalParameter<'a>], &'a [Statement<'a>], usize);

fn top_handler_bodies<'a>(
    stmt: &'a Statement<'a>,
    react: &module::ReactHooks,
    scoping: &oxc_semantic::Scoping,
) -> Vec<HandlerSlice<'a>> {
    match stmt {
        Statement::FunctionDeclaration(f) => fn_body(f),
        Statement::VariableDeclaration(v) => var_handler_bodies(v, react, scoping),
        Statement::ExportDeclaration(e) => match &e.declaration {
            Declaration::VariableDeclaration(v) => var_handler_bodies(v, react, scoping),
            Declaration::FunctionDeclaration(f) => fn_body(f),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn fn_body<'a>(f: &'a oxc_ast::ast::Function<'a>) -> Vec<HandlerSlice<'a>> {
    let Some(b) = &f.body else { return Vec::new() };
    vec![(
        f.params.items.as_slice(),
        b.statements.as_slice(),
        f.span.start as usize,
    )]
}

fn var_handler_bodies<'a>(
    v: &'a oxc_ast::ast::VariableDeclaration<'a>,
    react: &module::ReactHooks,
    scoping: &oxc_semantic::Scoping,
) -> Vec<HandlerSlice<'a>> {
    let mut out = Vec::new();
    for d in &v.declarations {
        let Some(mut init) = d.init.as_ref().map(expr::unwrap_expr) else {
            continue;
        };
        if let Expression::CallExpression(call) = init {
            if react.is_hook_call(&call.callee, scoping, "useCallback") {
                if let Some(cb) = call.arguments.first().and_then(|a| a.as_expression()) {
                    init = expr::unwrap_expr(cb);
                }
            }
        }
        match init {
            Expression::ArrowFunctionExpression(a) => {
                if let ArrowFunctionBody::FunctionBody(body) = &a.body {
                    out.push((
                        a.params.items.as_slice(),
                        body.statements.as_slice(),
                        a.span.start as usize,
                    ));
                }
            }
            Expression::FunctionExpression(f) => {
                if let Some(b) = &f.body {
                    out.push((
                        f.params.items.as_slice(),
                        b.statements.as_slice(),
                        f.span.start as usize,
                    ));
                }
            }
            _ => {}
        }
    }
    out
}
