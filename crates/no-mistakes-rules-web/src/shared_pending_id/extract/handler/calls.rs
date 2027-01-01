//! Call classification and collection-usage helpers for handler analysis.

use super::super::expr::{is_clear_literal, symbol_of, unwrap_expr};
use super::super::state::UnitScope;
use oxc_ast::ast::{ArrowFunctionBody, CallExpression, Expression, ObjectPropertyKind, Statement};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, SymbolId};

pub(in super::super) fn sym_path_of(
    expr: &Expression<'_>,
    scoping: &Scoping,
) -> Option<(SymbolId, Vec<String>)> {
    match unwrap_expr(expr) {
        Expression::Identifier(id) => {
            let sym = scoping.get_reference(id.reference_id()).symbol_id()?;
            Some((sym, Vec::new()))
        }
        Expression::StaticMemberExpression(m) => {
            let mut props = vec![m.property.name.to_string()];
            let mut cur = unwrap_expr(&m.object);
            loop {
                match cur {
                    Expression::StaticMemberExpression(inner) => {
                        props.push(inner.property.name.to_string());
                        cur = unwrap_expr(&inner.object);
                    }
                    Expression::Identifier(id) => {
                        let sym = scoping.get_reference(id.reference_id()).symbol_id()?;
                        props.reverse();
                        return Some((sym, props));
                    }
                    _ => return None,
                }
            }
        }
        _ => None,
    }
}

pub(super) fn is_updater_returning_clear(expr: &Expression<'_>) -> bool {
    let Expression::ArrowFunctionExpression(arrow) = unwrap_expr(expr) else {
        return false;
    };
    match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => match body.statements.as_slice() {
            [Statement::ReturnStatement(r)] => r.argument.as_ref().is_some_and(is_clear_literal),
            _ => false,
        },
        body => body.as_expression().is_some_and(is_clear_literal),
    }
}

pub(in super::super) fn is_read_only_call(call: &CallExpression<'_>, scoping: &Scoping) -> bool {
    let Expression::Identifier(id) = unwrap_expr(&call.callee) else {
        return false;
    };
    if id.name != "fetch" || symbol_of(&call.callee, scoping).is_some() {
        return false;
    }
    let Some(url) = call.arguments.first().and_then(|a| a.as_expression()) else {
        return false;
    };
    let simple_url = match unwrap_expr(url) {
        Expression::StringLiteral(_) => true,
        Expression::TemplateLiteral(t) => t
            .expressions
            .iter()
            .all(|v| matches!(v, Expression::Identifier(_))),
        _ => false,
    };
    if !simple_url || call.arguments.len() != 2 {
        return simple_url && call.arguments.len() == 1;
    }
    let Some(Expression::ObjectExpression(opts)) =
        call.arguments[1].as_expression().map(unwrap_expr)
    else {
        return false;
    };
    opts.properties.iter().all(|prop| {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            return false;
        };
        let Some(key) = p.key.static_name() else {
            return false;
        };
        match (key.as_str(), unwrap_expr(&p.value)) {
            (Some("method"), Expression::StringLiteral(s)) => matches!(
                no_mistakes_core::ast::js_literal(s)
                    .to_ascii_uppercase()
                    .as_str(),
                "GET" | "HEAD" | "OPTIONS"
            ),
            (Some("signal"), Expression::StaticMemberExpression(m)) => {
                matches!(unwrap_expr(&m.object), Expression::Identifier(_))
            }
            _ => false,
        }
    })
}

pub(in super::super) fn is_collection_usage(
    stmts: &[Statement<'_>],
    scope: &UnitScope,
    scoping: &Scoping,
) -> Vec<usize> {
    struct ColUse<'a> {
        scope: &'a UnitScope,
        scoping: &'a Scoping,
        found: Vec<usize>,
    }
    impl<'a> Visit<'a> for ColUse<'_> {
        fn visit_expression(&mut self, expr: &Expression<'a>) {
            match expr {
                Expression::CallExpression(call) => {
                    if let Expression::StaticMemberExpression(m) = unwrap_expr(&call.callee) {
                        if matches!(m.property.name.as_str(), "has" | "get" | "includes") {
                            if let Some(sym) = symbol_of(&m.object, self.scoping) {
                                if let Some(&id) = self.scope.state_syms.get(&sym) {
                                    self.found.push(id);
                                }
                            }
                        }
                    }
                }
                Expression::ComputedMemberExpression(m) => {
                    if let Some(sym) = symbol_of(&m.object, self.scoping) {
                        if let Some(&id) = self.scope.state_syms.get(&sym) {
                            self.found.push(id);
                        }
                    }
                }
                _ => {}
            }
            oxc_ast_visit::walk::walk_expression(self, expr);
        }
    }
    let mut v = ColUse {
        scope,
        scoping,
        found: Vec::new(),
    };
    for s in stmts {
        v.visit_statement(s);
    }
    v.found
}
