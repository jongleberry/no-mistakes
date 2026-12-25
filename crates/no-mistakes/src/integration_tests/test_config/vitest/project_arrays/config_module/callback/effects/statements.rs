//! The statements that run before the runner reads the config.
use super::super::Unstable;
use super::{constants, Ctx, Effects, Mentions};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Declaration, Expression, FunctionBody, Program, Statement, VariableDeclaration,
    VariableDeclarator,
};
use oxc_ast_visit::Visit;
use std::collections::{BTreeMap, BTreeSet};

/// Names that a statement of the module changes, also in the first value of a variable:
/// `const count = include.push('...')`.
pub(in super::super) fn changed_by_module(program: &Program<'_>, ctx: &Ctx<'_, '_>) -> Unstable {
    let statements = program.body.iter().filter(|item| {
        declared_variables(item).is_some()
            || !(item.is_module_declaration() || item.is_declaration())
    });
    // A call of a function reads the names in its body, so its declaration changes none.
    changed(statements, ctx, |variable| !holds_function(variable))
}

/// Declared names that a call or an assignment before the `return` can change.
pub(in super::super) fn changed_names<'a>(body: &FunctionBody<'a>, ctx: &Ctx<'a, '_>) -> Unstable {
    let statements = body.statements.iter();
    changed(
        statements.take_while(|item| !matches!(item, Statement::ReturnStatement(_))),
        ctx,
        |_| true,
    )
}

fn changed<'s, 'a: 's>(
    statements: impl Iterator<Item = &'s Statement<'a>> + Clone,
    ctx: &Ctx<'a, '_>,
    runs: impl Fn(&VariableDeclarator<'a>) -> bool,
) -> Unstable {
    let names = |spreads| {
        let mut effects = Effects {
            mentions: Mentions {
                names: BTreeSet::new(),
                ctx,
            },
            spreads,
            initializer: false,
            called: BTreeMap::new(),
        };
        for statement in statements.clone() {
            let Some(declared) = declared_variables(statement) else {
                effects.visit_statement(statement);
                continue;
            };
            for variable in declared.declarations.iter().filter(|item| runs(item)) {
                effects.visit_variable_declarator(variable);
            }
        }
        let mut names = effects.mentions.names;
        names.retain(|name| !constants::is_constant(name, ctx));
        names
    };
    let changed = names(false);
    Unstable {
        names: changed.clone(),
        changed,
        spreads: names(true),
    }
}

/// The variables of `const name = value`, exported or not.
fn declared_variables<'s, 'a>(statement: &'s Statement<'a>) -> Option<&'s VariableDeclaration<'a>> {
    match statement {
        Statement::VariableDeclaration(declaration) => Some(declaration),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::VariableDeclaration(declaration) => Some(declaration),
            _ => None,
        },
        _ => None,
    }
}

fn holds_function(variable: &VariableDeclarator<'_>) -> bool {
    variable.init.as_ref().is_some_and(|value| {
        matches!(
            unwrap_ts_wrappers(value),
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
        )
    })
}
