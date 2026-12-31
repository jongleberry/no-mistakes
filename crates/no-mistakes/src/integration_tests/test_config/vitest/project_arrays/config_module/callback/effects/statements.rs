//! The statements that run before the runner reads the config.
use super::super::Unstable;
use super::{constants, imported, Ctx, Effects, Mentions};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Declaration, Expression, Program, Statement, VariableDeclaration, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeMap, BTreeSet};

/// Names that a statement of the module changes, also in the first value of a variable:
/// `const count = include.push('...')`.
pub(in super::super) fn changed_by_module<'a>(
    program: &Program<'a>,
    ctx: &Ctx<'a, '_>,
) -> Unstable {
    let statements = program.body.iter().filter(|item| {
        declared_variables(item).is_some()
            || !(item.is_module_declaration() || item.is_declaration())
    });
    // A call of a function reads the names in its body, so its declaration changes none.
    let mut writes = Vec::new();
    let visitor = |spreads| Effects {
        mentions: Mentions {
            names: BTreeSet::new(),
            ctx,
        },
        spreads,
        initializer: false,
        called: BTreeMap::new(),
    };
    let mut visitors = [visitor(false), visitor(true)];
    let mut handled = |value: &Expression<'a>, visitors: &mut [Effects<'a, '_, '_>; 2]| {
        let Expression::CallExpression(call) = unwrap_ts_wrappers(value) else {
            return false;
        };
        match imported::inspect(call, ctx) {
            None => return false,
            Some(imported::Effect::Read) => {
                for effects in visitors {
                    walk::walk_arguments(effects, &call.arguments);
                }
            }
            Some(imported::Effect::Write(write)) => {
                for effects in visitors {
                    walk::walk_arguments(effects, &call.arguments);
                }
                let mut mentions = Mentions {
                    names: BTreeSet::new(),
                    ctx,
                };
                mentions.visit_arguments(&call.arguments);
                mentions
                    .names
                    .retain(|name| !constants::is_constant(name, ctx));
                writes.push((write, mentions.names));
            }
            Some(imported::Effect::Unknown) => {
                for effects in visitors {
                    effects.mentions.visit_arguments(&call.arguments);
                }
            }
        }
        true
    };
    for statement in statements {
        if let Some(declared) = declared_variables(statement) {
            for variable in declared
                .declarations
                .iter()
                .filter(|item| !holds_function(item))
            {
                if !variable
                    .init
                    .as_ref()
                    .is_some_and(|value| handled(value, &mut visitors))
                {
                    for effects in &mut visitors {
                        effects.visit_variable_declarator(variable);
                    }
                }
            }
        } else if !matches!(statement, Statement::ExpressionStatement(expr) if handled(&expr.expression, &mut visitors))
        {
            for effects in &mut visitors {
                effects.visit_statement(statement);
            }
        }
    }
    let [changed, spreads] = visitors.map(|effects| {
        let mut names = effects.mentions.names;
        names.retain(|name| !constants::is_constant(name, ctx));
        names
    });
    Unstable {
        names: changed.clone(),
        changed,
        spreads,
        writes,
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
