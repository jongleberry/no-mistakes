use super::{BindingPattern, Declaration, Expression, Program, Statement, VariableDeclaration};
use no_mistakes_ts_facts::fx::{fx_map, FxHashMap};

pub(in crate::codebase::check_facts) fn has_options(program: &Program<'_>) -> bool {
    // A support module can mutate a live import and export it again
    // without declaring any object of its own.
    if program.body.iter().any(|stmt| {
        matches!(stmt, Statement::ImportDeclaration(import)
        if !import.import_kind.is_type() && import.specifiers.is_some())
    }) && program.body.iter().any(|stmt| match stmt {
        Statement::ExportNamedDeclaration(list) => !list.export_kind.is_type(),
        Statement::ExportDefaultDeclaration(_) => true,
        _ => variables(stmt).is_some_and(|vars| {
            vars.declarations.iter().any(|var| {
                matches!(
                    var.init.as_ref().map(Expression::get_inner_expression),
                    Some(Expression::Identifier(_))
                )
            })
        }),
    }) {
        return true;
    }
    program.body.iter().filter_map(variables).any(|vars| {
        vars.kind.is_const()
            && vars.declarations.iter().any(|var| {
                matches!(
                    var.init.as_ref().map(Expression::get_inner_expression),
                    Some(Expression::ObjectExpression(_))
                )
            })
    })
}

pub(super) fn key_values(program: &Program<'_>) -> FxHashMap<String, bool> {
    let mut values = fx_map();
    let mut aliases = Vec::new();
    for declaration in program.body.iter().filter_map(variables) {
        if !declaration.kind.is_const() {
            continue;
        }
        for variable in &declaration.declarations {
            let (BindingPattern::BindingIdentifier(binding), Some(init)) =
                (&variable.id, &variable.init)
            else {
                continue;
            };
            match init.get_inner_expression() {
                Expression::StringLiteral(value) => {
                    if let Some(key) = value.value.as_str() {
                        values.insert(
                            binding.name.to_string(),
                            !super::overrides_project_page(key),
                        );
                    }
                }
                Expression::Identifier(source) => {
                    aliases.push((binding.name.to_string(), source.name.to_string()));
                }
                _ => {}
            }
        }
    }
    for _ in 0..aliases.len() {
        let mut changed = false;
        for (target, source) in &aliases {
            if values.contains_key(target) {
                continue;
            }
            if let Some(value) = values.get(source).copied() {
                values.insert(target.clone(), value);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    values
}

fn variables<'a>(statement: &'a Statement<'a>) -> Option<&'a VariableDeclaration<'a>> {
    match statement {
        Statement::VariableDeclaration(declaration) => Some(declaration),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::VariableDeclaration(declaration) => Some(declaration),
            _ => None,
        },
        _ => None,
    }
}
