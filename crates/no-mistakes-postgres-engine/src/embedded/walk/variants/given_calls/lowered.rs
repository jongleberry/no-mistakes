//! One call that got a returned statement, lowered on its own.

use super::super::super::imported::args::{is_builder, named_fragment};
use super::super::super::ScopeVisitor;
use crate::embedded::helpers::program::lower::{lower_call, Ctx};
use crate::embedded::helpers::program::{Expr, Param, Program, Stmt};
use crate::embedded::helpers::{GivenCall, SiteArg};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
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
            } else if let Some(value) = self.given_value(&name, call.span.start) {
                params.push(param(&name, false));
                args.push(value);
            }
            seen.push(name);
        }
        let rebound =
            |name: &str| self.functions.is_tag_shadowed(name) || self.shadowed_locally(name);
        let value_used = !self.statement_calls.contains(&call.span.start);
        let line = byte_offset_to_line(self.source, call.span.start as usize);
        let lowered = lower_call(
            call,
            &Ctx {
                source: self.source,
                tags: self.functions.imported_sql_tags(),
                builder_types: &self.sql_statement_types,
                rebound: &rebound,
                throws: &Default::default(),
            },
        );
        let lowered = match lowered {
            Stmt::Expr(expr) if value_used && !matches!(expr, Expr::Pure(_)) => Stmt::Return(
                Some(expr),
                crate::embedded::helpers::program::Mark {
                    line,
                    origin: call.span.start,
                },
            ),
            other => other,
        };
        body.push(lowered);
        GivenCall {
            program: std::sync::Arc::new(Program::new(params, body)),
            args,
            span: (call.span.start, call.span.end),
            line,
            value_used,
            repeated: self.append_crosses_function(statement)
                || texts.iter().any(|text| self.outlives_the_walked_code(text)),
        }
    }

    /// Whether the statement of `text` was made before the innermost loop or
    /// function that is walked now, which may run any number of times. A second
    /// name for the statement can be declared inside of it.
    pub(super) fn outlives_the_walked_code(&self, text: &str) -> bool {
        let sites = self.imported_sites.borrow();
        let (root, _) = sites.split(text);
        let before_loop = self.innermost_loop.is_some_and(|start| {
            let made = sites.made_at(&root);
            let inputs = self.member_query_proof.loop_inputs.get(&start);
            made < start || inputs.is_some_and(|span| made >= span.start && made < span.end)
        });
        let function = self.function_scopes.last().copied().unwrap_or(0);
        before_loop
            || self.scopes[..function].iter().any(|scope| {
                scope.values().any(|binding| {
                    let text = binding.sql.as_ref();
                    text.is_some_and(|text| sites.split(text).0 == root)
                })
            })
    }

    /// What the call is told about another value it gets. `None` for SQL whose
    /// text is not complete here: the call may not use it.
    fn given_value(&self, name: &str, position: u32) -> Option<SiteArg> {
        if is_builder(self, name) {
            return named_fragment(self, name).filter(|_| !self.is_captured(name, position));
        }
        if self
            .binding(name)
            .is_some_and(|b| b.sql_builder || b.builder_identity.is_some())
        {
            return None;
        }
        self.returned_texts(name)
            .is_empty()
            .then_some(SiteArg::Plain)
    }
}

fn param(name: &str, builder: bool) -> Param {
    Param {
        name: name.to_string(),
        builder,
        scalar: false,
        scalar_type: None,
        array: false,
        default: None,
        fields: None,
    }
}
