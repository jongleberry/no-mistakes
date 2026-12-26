use super::literals::{line_for_offset, unwrap_ast};
use super::{is_client_init, TsCollector};
use crate::facts::DynamoFileFacts;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Declaration, ExportDefaultDeclarationKind, Expression,
    FunctionBody, Program, Statement,
};
use rustc_hash::FxHashMap;

/// Select direct SDK imports, possible re-exported commands and configured wrappers.
pub fn has_ts_dynamodb_hint(source: &str, custom_wrappers: &[String]) -> bool {
    let factory = source.contains("import") && (source.contains("\".") || source.contains("'."));
    let named = source.contains("Command") || source.contains("DynamoDB");
    source.contains("@aws-sdk/client-dynamodb")
        || (source.contains("send") && (factory || named))
        || source.contains("@aws-sdk/lib-dynamodb")
        || custom_wrappers.iter().any(|w| source.contains(w.as_str()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Client,
    Command,
}

type Origin = (String, String);

#[derive(Clone, Debug)]
pub(super) struct Pair {
    line: usize,
    receiver: Option<Origin>,
    argument: Option<Origin>,
}

/// Preserve import provenance until the session can resolve relative modules.
#[derive(Clone, Debug)]
pub struct PreparedDynamoFile {
    pub(super) facts: DynamoFileFacts,
    pub(super) exports: FxHashMap<String, Role>,
    pub(super) pairs: Vec<Pair>,
}

/// Result of looking up an imported provider module during projection.
pub enum ProviderLookup<'a> {
    Prepared(&'a PreparedDynamoFile),
    Unreadable(String),
}

impl PreparedDynamoFile {
    pub fn project<'a>(
        &self,
        resolve: impl Fn(&str) -> Option<ProviderLookup<'a>>,
    ) -> DynamoFileFacts {
        let mut facts = self.facts.clone();
        let mut unreadable_error = None;
        let check = |origin: &Option<Origin>, expected: Role| match origin {
            Some((source, name)) => match resolve(source) {
                Some(ProviderLookup::Prepared(target)) => {
                    (target.exports.get(name) == Some(&expected), None)
                }
                Some(ProviderLookup::Unreadable(err)) => (false, Some(err)),
                None => (false, None),
            },
            None => (false, None),
        };
        for pair in &self.pairs {
            let (recv_hit, recv_err) = check(&pair.receiver, Role::Client);
            let (arg_hit, arg_err) = check(&pair.argument, Role::Command);
            if let Some(err) = recv_err.or(arg_err) {
                unreadable_error.get_or_insert(err);
            } else if recv_hit || arg_hit {
                facts.unresolved_send_lines.push(pair.line);
            }
        }
        if facts.parse_error.is_none() {
            facts.parse_error = unreadable_error;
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
        let receiver = origin(&client.callee);
        let argument = origin(&command.callee);
        if receiver.is_some() || argument.is_some() {
            self.factory_pairs.push(Pair {
                line: line_for_offset(self.source, call.span.start as usize),
                receiver,
                argument,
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

pub(super) fn exports(
    program: &Program<'_>,
    collector: &TsCollector<'_>,
) -> FxHashMap<String, Role> {
    let mut names = FxHashMap::default();
    let mut record = |name: &str, value: Option<&Expression<'_>>| {
        let Some(expr) = value else { return };
        if is_client_init(expr, &collector.imports, &collector.local_clients.bindings) {
            names.insert(name.to_owned(), Role::Client);
        } else if collector.match_command_new(expr).is_some() {
            names.insert(name.to_owned(), Role::Command);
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
