use super::literals::{line_for_offset, unwrap_ast};
use super::{is_client_init, TsCollector};
use crate::facts::DynamoFileFacts;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Declaration, ExportDefaultDeclarationKind, Expression,
    FunctionBody, Program, Statement,
};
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
            let name = id.name.as_str();
            if self.import_shadowed(name) {
                return None;
            }
            self.imports.local_factories.get(name).cloned()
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

fn returned<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Expression<'a>> {
    let [Statement::ReturnStatement(ret)] = body.statements.as_slice() else {
        return None;
    };
    ret.argument.as_ref()
}

fn factory<'a>(expr: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    match unwrap_ast(expr) {
        Expression::ArrowFunctionExpression(f) => f
            .body
            .as_expression()
            .or_else(|| f.body.as_function_body().and_then(returned)),
        Expression::FunctionExpression(f) => f.body.as_deref().and_then(returned),
        _ => None,
    }
}

pub(super) fn exports(program: &Program<'_>, collector: &TsCollector<'_>) -> FxHashSet<String> {
    let mut names = FxHashSet::default();
    let mut record = |name: &str, value: Option<&Expression<'_>>| {
        if value.is_some_and(|expr| {
            is_client_init(expr, &collector.imports) || collector.match_command_new(expr).is_some()
        }) {
            names.insert(name.to_owned());
        }
    };
    for stmt in &program.body {
        match stmt {
            Statement::ExportDefaultDeclaration(export) => {
                let result = match &export.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                        f.body.as_deref().and_then(returned)
                    }
                    other => other.as_expression().and_then(factory),
                };
                record("default", result);
            }
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(f) => {
                    if let Some(id) = &f.id {
                        record(id.name.as_str(), f.body.as_deref().and_then(returned));
                    }
                }
                Declaration::VariableDeclaration(vars) => {
                    for var in &vars.declarations {
                        if let BindingPattern::BindingIdentifier(id) = &var.id {
                            record(id.name.as_str(), var.init.as_ref().and_then(factory));
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    names
}
