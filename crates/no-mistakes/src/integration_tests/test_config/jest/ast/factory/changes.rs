//! A reference in a callback prefix can expose a list to a write, including
//! through an alias or an initializer. Do not try to evaluate the call.
use super::shared;
use oxc_ast::ast::{Expression, FunctionBody, IdentifierReference, Statement};
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct References(BTreeSet<String>);

impl<'a> Visit<'a> for References {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.0.insert(id.name.to_string());
    }
}

pub(super) struct Changes {
    names: BTreeSet<String>,
    initializers: BTreeSet<String>,
    holders: Vec<Span>,
}

impl Changes {
    pub(super) fn new<'a>(
        body: &'a FunctionBody<'a>,
        bindings: &BTreeMap<String, &'a Expression<'a>>,
    ) -> Self {
        let mut statements = References::default();
        let mut initializers = References::default();
        for statement in &body.statements {
            match statement {
                Statement::VariableDeclaration(_) => initializers.visit_statement(statement),
                Statement::ExpressionStatement(_) => statements.visit_statement(statement),
                _ => {}
            }
        }
        let mut names = statements.0;
        names.extend(initializers.0.iter().cloned());
        // A write through an object can reach values inside its initializer,
        // including those supplied by spreads and nested bindings. Follow each
        // name once so alias cycles cannot keep the walk going.
        let mut pending: Vec<_> = names.iter().cloned().collect();
        let mut holders = Vec::new();
        while let Some(name) = pending.pop() {
            let Some(value) = bindings.get(&name) else {
                continue;
            };
            let value = super::unwrap_ts_wrappers(value);
            holders.push(value.span());
            let mut held = References::default();
            held.visit_expression(value);
            for reference in held.0 {
                if names.insert(reference.clone()) {
                    pending.push(reference);
                }
            }
        }
        // The returned expression may use a different alias for the same value.
        let starts: BTreeSet<_> = holders.iter().map(|span| span.start).collect();
        for (name, expr) in bindings {
            let resolved = shared::expression_value(expr, bindings);
            if starts.contains(&super::unwrap_ts_wrappers(resolved).span().start) {
                names.insert(name.clone());
            }
        }
        Self {
            names,
            initializers: initializers.0,
            holders,
        }
    }

    pub(super) fn affects(&self, value: &Expression<'_>) -> bool {
        let mut reads = References::default();
        reads.visit_expression(value);
        !reads.0.is_disjoint(&self.names)
            || self
                .holders
                .iter()
                .any(|holder| holder.contains_inclusive(value.span()))
    }

    pub(super) fn used_in_initializer(&self, name: &str) -> bool {
        self.initializers.contains(name)
    }
}
