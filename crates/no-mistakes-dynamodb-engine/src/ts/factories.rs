use super::literals::{line_for_offset, unwrap_ast};
use super::{is_client_init, TsCollector};
use crate::facts::DynamoFileFacts;
use oxc_ast::ast::{BindingPattern, CallExpression, Declaration, Expression, Program, Statement};
use rustc_hash::FxHashSet;

type Origin = (String, String);

#[derive(Clone, Debug)]
pub(super) struct Pair {
    line: usize,
    receiver: Origin,
    argument: Option<Origin>,
}

/// Preserve import provenance until the session can resolve relative modules.
#[derive(Clone, Debug)]
pub struct PreparedDynamoFile {
    pub(super) facts: DynamoFileFacts,
    pub(super) exports: FxHashSet<String>,
    pub(super) pairs: Vec<Pair>,
}

impl PreparedDynamoFile {
    pub fn project<'a>(&self, resolve: impl Fn(&str) -> Option<&'a Self>) -> DynamoFileFacts {
        let mut facts = self.facts.clone();
        let sdk = |(source, name): &Origin| {
            resolve(source).is_some_and(|file| file.exports.contains(name))
        };
        for pair in &self.pairs {
            if sdk(&pair.receiver) || pair.argument.as_ref().is_some_and(sdk) {
                facts.unresolved_send_lines.push(pair.line);
            }
        }
        facts.unresolved_send_lines.sort_unstable();
        facts.unresolved_send_lines.dedup();
        facts
    }
}

impl TsCollector<'_> {
    pub(super) fn record_factory_pair(
        &mut self,
        call: &CallExpression<'_>,
        receiver: &Expression<'_>,
        arg: &Expression<'_>,
    ) {
        let (Expression::CallExpression(client), Expression::CallExpression(command)) =
            (receiver, unwrap_ast(arg))
        else {
            return;
        };
        let origin = |expr: &Expression<'_>| {
            let Expression::Identifier(id) = unwrap_ast(expr) else {
                return None;
            };
            self.imports.local_factories.get(id.name.as_str()).cloned()
        };
        if let Some(receiver) = origin(&client.callee) {
            self.factory_pairs.push(Pair {
                line: line_for_offset(self.source, call.span.start as usize),
                receiver,
                argument: origin(&command.callee),
            });
        }
    }
}

pub(super) fn exports(program: &Program<'_>, collector: &TsCollector<'_>) -> FxHashSet<String> {
    let mut names = FxHashSet::default();
    let sdk = |expr: &Expression<'_>| {
        is_client_init(expr, &collector.imports) || collector.match_command_new(expr).is_some()
    };
    for stmt in &program.body {
        let Statement::ExportDeclaration(export) = stmt else {
            continue;
        };
        let Declaration::VariableDeclaration(vars) = &export.declaration else {
            continue;
        };
        for var in &vars.declarations {
            let (
                BindingPattern::BindingIdentifier(id),
                Some(Expression::ArrowFunctionExpression(arrow)),
            ) = (&var.id, &var.init)
            else {
                continue;
            };
            if arrow.body.as_expression().is_some_and(sdk) {
                names.insert(id.name.to_string());
            }
        }
    }
    names
}
