mod batch_expr;
mod control_flow;
mod expr;
mod imports;
mod literals;
mod scope;
mod visit;
mod visit_calls;

use crate::facts::{DynamoFileFacts, DynamoLanguage, DynamoOpKind};
use imports::TsDynamoImports;
use literals::{capture_static_expr, ConstBindings, StaticExpr};
use oxc_ast::ast::{BindingPattern, Declaration, Expression, Program, Statement};
use oxc_ast_visit::Visit;
use oxc_span::Span;
use rustc_hash::FxHashMap;
use std::path::Path;
use visit::TsCollector;

/// Extract normalized DynamoDB operation facts from one TypeScript/JavaScript file.
pub fn extract_ts_file_facts(
    path: &Path,
    rel_path: &str,
    source: &str,
    custom_wrappers: &[String],
) -> DynamoFileFacts {
    if !source.contains("@aws-sdk/client-dynamodb")
        && !source.contains("@aws-sdk/lib-dynamodb")
        && !custom_wrappers.iter().any(|w| source.contains(w.as_str()))
    {
        return DynamoFileFacts {
            file: rel_path.to_owned(),
            language: DynamoLanguage::TypeScript,
            operations: Vec::new(),
            parse_error: None,
        };
    }
    match no_mistakes_ts_facts::ast::with_program(path, source, |program, src| {
        analyze_program(rel_path, program, src, custom_wrappers)
    }) {
        Ok(facts) => facts,
        Err(error) => DynamoFileFacts {
            file: rel_path.to_owned(),
            language: DynamoLanguage::TypeScript,
            operations: Vec::new(),
            parse_error: Some(format!("{error:#}")),
        },
    }
}

fn analyze_program(
    rel_path: &str,
    program: &Program<'_>,
    source: &str,
    custom_wrappers: &[String],
) -> DynamoFileFacts {
    let mut imports = TsDynamoImports::collect(program, custom_wrappers);
    let mut consts = ConstBindings::default();
    collect_top_consts(program, source, &mut consts, &mut imports);
    let mut collector = TsCollector {
        rel_path,
        source,
        imports,
        consts,
        command_vars: FxHashMap::default(),
        local_paginator_scopes: vec![FxHashMap::default()],
        loop_depth: 0,
        loop_header: None,
        for_await_paginator: false,
        direct_return_call_start: None,
        scope_stack: Vec::new(),
        wrapper_ops: FxHashMap::default(),
        current_fn: None,
        operations: Vec::new(),
    };
    collector.visit_program(program);
    collector.pop_paginator_scope();
    DynamoFileFacts {
        file: rel_path.to_owned(),
        language: DynamoLanguage::TypeScript,
        operations: collector.operations,
        parse_error: None,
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
    imports: &mut TsDynamoImports,
) {
    for stmt in &program.body {
        if let Statement::VariableDeclaration(var) = stmt {
            record_var_decl(var, source, consts, imports);
        } else if let Statement::ExportDeclaration(exp) = stmt {
            if let Declaration::VariableDeclaration(var) = &exp.declaration {
                record_var_decl(var, source, consts, imports);
            }
        }
    }
}

fn record_var_decl(
    var: &oxc_ast::ast::VariableDeclaration<'_>,
    source: &str,
    consts: &mut ConstBindings,
    imports: &mut TsDynamoImports,
) {
    for decl in &var.declarations {
        let BindingPattern::BindingIdentifier(id) = &decl.id else {
            continue;
        };
        let Some(init) = &decl.init else { continue };
        let name = id.name.as_str().to_owned();
        if is_client_init(init, imports) {
            imports.client_vars.insert(name.clone());
        }
        consts.insert(name, capture_static_expr(init, consts, source));
    }
}

pub(super) fn is_client_init(expr: &Expression<'_>, imports: &TsDynamoImports) -> bool {
    match expr {
        Expression::NewExpression(new_expr) => {
            matches!(&new_expr.callee, Expression::Identifier(id) if imports.client_classes.contains(id.name.as_str()))
        }
        Expression::CallExpression(call) => {
            if let Expression::StaticMemberExpression(member) = &call.callee {
                if member.property.name == "from" {
                    if let Expression::Identifier(id) = &member.object {
                        return imports.client_classes.contains(id.name.as_str());
                    }
                }
            }
            false
        }
        _ => false,
    }
}

pub(super) type LocalPaginatorEntry = (DynamoOpKind, Span, Option<StaticExpr>);

impl<'a> TsCollector<'a> {
    pub(super) fn push_paginator_scope(&mut self) {
        self.local_paginator_scopes.push(FxHashMap::default());
    }

    fn record_deferred_paginator(&mut self, (op, span, captured): LocalPaginatorEntry) {
        let prev_fn = self.current_fn.take();
        self.record_captured_op(span, op, captured, None);
        self.current_fn = prev_fn;
    }

    pub(super) fn pop_paginator_scope(&mut self) {
        let Some(scope) = self.local_paginator_scopes.pop() else {
            return;
        };
        let mut pending: Vec<_> = scope.into_values().collect();
        pending.sort_by_key(|(_, span, _)| span.start);
        for entry in pending {
            self.record_deferred_paginator(entry);
        }
    }

    pub(super) fn insert_local_paginator(&mut self, name: String, entry: LocalPaginatorEntry) {
        let scope = self.local_paginator_scopes.last_mut();
        if let Some(old) = scope.and_then(|s| s.insert(name, entry)) {
            self.record_deferred_paginator(old);
        }
    }

    pub(super) fn take_local_paginator(&mut self, name: &str) -> Option<LocalPaginatorEntry> {
        for scope in self.local_paginator_scopes.iter_mut().rev() {
            if let Some(found) = scope.remove(name) {
                return Some(found);
            }
        }
        None
    }
}
