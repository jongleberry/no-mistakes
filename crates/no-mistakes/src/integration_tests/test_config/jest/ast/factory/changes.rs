//! A reference in a callback prefix can expose a list to a write, including
//! through an alias or an initializer. Do not try to evaluate the call.
use super::shared;
use oxc_ast::ast::{Expression, FunctionBody, IdentifierReference, Statement};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;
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
        // Two module bindings may already resolve to the same array.
        let spans: BTreeSet<_> = names
            .iter()
            .filter_map(|name| bindings.get(name))
            .map(|expr| shared::expression_value(expr, bindings).span().start)
            .collect();
        for (name, expr) in bindings {
            if spans.contains(&shared::expression_value(expr, bindings).span().start) {
                names.insert(name.clone());
            }
        }
        Self {
            names,
            initializers: initializers.0,
        }
    }

    pub(super) fn affects(&self, value: &Expression<'_>) -> bool {
        let mut reads = References::default();
        reads.visit_expression(value);
        !reads.0.is_disjoint(&self.names)
    }

    pub(super) fn used_in_initializer(&self, name: &str) -> bool {
        self.initializers.contains(name)
    }
}
