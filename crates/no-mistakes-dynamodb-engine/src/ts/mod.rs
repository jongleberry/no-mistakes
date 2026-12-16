mod batch_call;
pub(crate) mod batch_expr;
mod batch_return;
mod batch_switch;
mod batch_try;
mod bounds;
mod branch_flow;
mod client_scope;
mod command_join;
mod const_scope;
mod control_flow;
pub(crate) mod delay;
mod exit_frames;
mod expr;
mod factories;
mod flow;
pub use factories::PreparedDynamoFile;
mod imports;
mod literals;
mod loop_carry;
mod member_mut;
mod metadata;
mod operations;
mod scope;
mod send;
mod try_flow;
mod visit;
mod visit_calls;
use crate::facts::{DynamoFileFacts, DynamoLanguage, DynamoOpKind};
use imports::TsDynamoImports;
use literals::{capture_static_expr, ConstBindings, StaticExpr};
use oxc_ast::ast::{BindingPattern, Declaration, Expression, Program, Statement};
use oxc_ast_visit::Visit;
use oxc_span::Span;
use rustc_hash::FxHashMap;
use send::is_client_init;
use std::path::Path;
use visit::TsCollector;

/// Select direct SDK imports, possible re-exported commands and configured wrappers.
pub fn has_ts_dynamodb_hint(source: &str, custom_wrappers: &[String]) -> bool {
    let factory = source.contains("import") && (source.contains("\".") || source.contains("'."));
    let named = source.contains("Command") || source.contains("DynamoDB");
    source.contains("@aws-sdk/client-dynamodb")
        || (source.contains("send") && (factory || named))
        || source.contains("@aws-sdk/lib-dynamodb")
        || custom_wrappers.iter().any(|w| source.contains(w.as_str()))
}

/// Extract normalized DynamoDB operation facts from a pre-parsed TS/JS AST.
pub fn extract_ts_program_facts(
    rel_path: &str,
    program: &Program<'_>,
    source: &str,
    custom_wrappers: &[String],
) -> PreparedDynamoFile {
    analyze_program(rel_path, program, source, custom_wrappers)
}

/// Extract normalized DynamoDB operation facts from one TypeScript/JavaScript file.
pub fn extract_ts_file_facts(
    path: &Path,
    rel_path: &str,
    source: &str,
    custom_wrappers: &[String],
) -> DynamoFileFacts {
    if !has_ts_dynamodb_hint(source, custom_wrappers) {
        return DynamoFileFacts {
            file: rel_path.to_owned(),
            language: DynamoLanguage::TypeScript,
            operations: Vec::new(),
            unresolved_send_lines: Vec::new(),
            parse_error: None,
        };
    }
    match no_mistakes_ts_facts::ast::with_program(path, source, |program, src| {
        analyze_program(rel_path, program, src, custom_wrappers).facts
    }) {
        Ok(facts) => facts,
        Err(error) => DynamoFileFacts {
            file: rel_path.to_owned(),
            language: DynamoLanguage::TypeScript,
            operations: Vec::new(),
            unresolved_send_lines: Vec::new(),
            parse_error: Some(format!("{error:#}")),
        },
    }
}

fn analyze_program(
    rel_path: &str,
    program: &Program<'_>,
    source: &str,
    custom_wrappers: &[String],
) -> PreparedDynamoFile {
    let imports = TsDynamoImports::collect(program, custom_wrappers);
    let mut consts = ConstBindings::default();
    let mut top_clients = FxHashMap::default();
    collect_top_consts(program, source, &mut consts, &imports, &mut top_clients);
    let mut collector = TsCollector {
        rel_path,
        source,
        imports,
        consts,
        const_shadow_scopes: Vec::new(),
        in_for_left: false,
        in_var_decl: false,
        fn_scope_depths: vec![(0, 0, 0)],
        command_var_scopes: vec![FxHashMap::default()],
        client_var_scopes: vec![top_clients],
        local_paginator_scopes: vec![FxHashMap::default()],
        loop_depth: 0,
        flow: flow::index(program),
        for_await_paginator: false,
        direct_return_call_start: None,
        immediate_callee_start: None,
        reachable: true,
        return_exit_frames: Vec::new(),
        throw_exit_frames: Vec::new(),
        break_exit_frames: Vec::new(),
        finalizer_jump_gates: Vec::new(),
        pending_label: None,
        scope_stack: Vec::new(),
        wrapper_ops: FxHashMap::default(),
        current_fn: None,
        operations: operations::Operations::default(),
        factory_pairs: Vec::new(),
        unresolved_send_lines: Vec::new(),
    };
    collector.visit_program(program);
    collector.pop_paginator_scope();
    PreparedDynamoFile {
        exports: factories::exports(program, &collector),
        pairs: collector.factory_pairs,
        facts: DynamoFileFacts {
            file: rel_path.to_owned(),
            language: DynamoLanguage::TypeScript,
            operations: collector.operations.facts,
            unresolved_send_lines: collector.unresolved_send_lines,
            parse_error: None,
        },
    }
}

pub(super) fn member_callee_path(expr: &Expression<'_>) -> Option<String> {
    match expr {
        Expression::Identifier(id) => Some(id.name.as_str().to_owned()),
        Expression::StaticMemberExpression(m) => {
            let prefix = member_callee_path(&m.object)?;
            Some(format!("{prefix}.{}", m.property.name.as_str()))
        }
        _ => None,
    }
}

fn collect_top_consts(
    program: &Program<'_>,
    source: &str,
    consts: &mut ConstBindings,
    imports: &TsDynamoImports,
    client_vars: &mut FxHashMap<String, bool>,
) {
    for stmt in &program.body {
        if let Statement::VariableDeclaration(var) = stmt {
            record_var_decl(var, source, consts, imports, client_vars);
        } else if let Statement::ExportDeclaration(exp) = stmt {
            if let Declaration::VariableDeclaration(var) = &exp.declaration {
                record_var_decl(var, source, consts, imports, client_vars);
            }
        }
    }
}

fn record_var_decl(
    var: &oxc_ast::ast::VariableDeclaration<'_>,
    _source: &str,
    consts: &mut ConstBindings,
    imports: &TsDynamoImports,
    client_vars: &mut FxHashMap<String, bool>,
) {
    for decl in &var.declarations {
        let Some(init) = &decl.init else {
            for id in decl.id.get_binding_identifiers() {
                let name = id.name.as_str().to_owned();
                client_vars.insert(name.clone(), false);
                consts.insert(name, StaticExpr::Undefined);
            }
            continue;
        };
        let BindingPattern::BindingIdentifier(id) = &decl.id else {
            for id in decl.id.get_binding_identifiers() {
                let name = id.name.as_str().to_owned();
                client_vars.insert(name.clone(), false);
                consts.insert(name, StaticExpr::Dynamic);
            }
            continue;
        };
        let name = id.name.as_str().to_owned();
        client_vars.insert(name.clone(), is_client_init(init, imports));
        consts.insert(name, capture_static_expr(init, consts));
    }
}

pub(super) type LocalPaginatorEntry = (DynamoOpKind, Span, Option<StaticExpr>);
