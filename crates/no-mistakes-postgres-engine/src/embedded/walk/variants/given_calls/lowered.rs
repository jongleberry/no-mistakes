//! One call that got a returned statement, lowered on its own.

use super::super::super::imported::args::{is_builder, named_fragment};
use super::super::super::ScopeVisitor;
use crate::embedded::helpers::program::lower::{lower_call, Ctx};
use crate::embedded::helpers::program::{Expr, Param, Program, Stmt};
use crate::embedded::helpers::{GivenCall, SiteArg};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference};
use oxc_ast_visit::{walk, Visit};

/// The variables and the functions that a call's arguments name.
#[derive(Default)]
struct Named {
    values: Vec<String>,
    callees: Vec<String>,
}

impl<'a> Visit<'a> for Named {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.values.push(id.name.to_string());
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) {
            self.callees.push(callee.name.to_string());
            self.visit_arguments(&call.arguments);
        } else {
            walk::walk_call_expression(self, call);
        }
    }
}

impl ScopeVisitor<'_> {
    pub(super) fn given_call(&self, call: &CallExpression<'_>, statement: &str) -> GivenCall {
        let mut named = Named::default();
        named.visit_arguments(&call.arguments);
        if let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) {
            named.callees.push(callee.name.to_string());
        }
        let mut params = vec![param(statement, true)];
        let mut args = vec![SiteArg::Builder];
        let mut body = Vec::new();
        // A local function is a value, not the module's function of that name.
        for callee in named.callees {
            if self.shadowed_locally(&callee) && params.iter().all(|known| known.name != callee) {
                params.push(param(&callee, false));
                args.push(SiteArg::Scalar);
            }
        }
        let texts = self.returned_texts(statement);
        let mut seen = vec![statement.to_string()];
        for name in named.values {
            if seen.contains(&name) {
                continue;
            }
            let itself = || Expr::Ident(statement.to_string());
            if self.returned_texts(&name) == texts {
                body.push(Stmt::Let(name.clone(), itself()));
            } else if self
                .held_statements(&name)
                .is_some_and(|held| held.iter().any(|held| self.returned_texts(held) == texts))
            {
                body.push(Stmt::Let(name.clone(), Expr::Array(vec![itself()])));
            } else if let Some(value) = self.given_value(&name, call.span.start) {
                params.push(param(&name, false));
                args.push(value);
            }
            seen.push(name);
        }
        let rebound =
            |name: &str| self.functions.is_tag_shadowed(name) || self.shadowed_locally(name);
        body.push(lower_call(
            call,
            &Ctx {
                source: self.source,
                tags: self.functions.imported_sql_tags(),
                builder_types: &self.sql_statement_types,
                rebound: &rebound,
                throws: &Default::default(),
            },
        ));
        GivenCall {
            program: std::sync::Arc::new(Program::new(params, body)),
            args,
            span: (call.span.start, call.span.end),
            conditional: self.control_depth > 0
                || self.loop_depth > 0
                || self.append_crosses_function(statement),
        }
    }

    /// What the call is told about another value it gets. `None` for SQL whose
    /// text is not complete here: the call may not use it.
    fn given_value(&self, name: &str, position: u32) -> Option<SiteArg> {
        if is_builder(self, name) {
            return named_fragment(self, name).filter(|_| !self.is_captured(name, position));
        }
        (self.returned_texts(name).is_empty() && self.held_statements(name).is_none())
            .then_some(SiteArg::Scalar)
    }
}

fn param(name: &str, builder: bool) -> Param {
    Param {
        name: name.to_string(),
        builder,
        default: None,
        fields: None,
    }
}
