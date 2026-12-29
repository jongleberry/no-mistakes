use super::super::project_base::stable_symbol;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{BindingPattern, Declaration, Expression, Statement, VariableDeclaration};
use oxc_semantic::{Scoping, SymbolId};

pub(in super::super) fn declare(
    values: &mut FxHashMap<SymbolId, bool>,
    statements: &[Statement<'_>],
    scope: &Scoping,
) {
    let mut aliases = Vec::new();
    for declaration in statements.iter().filter_map(variables) {
        if !declaration.kind.is_const() {
            continue;
        }
        for variable in &declaration.declarations {
            let (BindingPattern::BindingIdentifier(binding), Some(init)) =
                (&variable.id, &variable.init)
            else {
                continue;
            };
            let Some(id) = binding.symbol_id.get() else {
                continue;
            };
            match init.get_inner_expression() {
                Expression::StringLiteral(value) => {
                    if let Some(key) = value.value.as_str() {
                        values.insert(id, !crate::playwright_urls::overrides_project_page(key));
                    }
                }
                Expression::Identifier(_) => {
                    if let Some(source) = stable_symbol(init, scope) {
                        aliases.push((id, source));
                    }
                }
                _ => {}
            }
        }
    }
    for _ in 0..aliases.len() {
        let mut changed = false;
        for &(target, source) in &aliases {
            if values.contains_key(&target) {
                continue;
            }
            if let Some(value) = values.get(&source).copied() {
                values.insert(target, value);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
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

pub(in super::super) fn status(
    values: &FxHashMap<SymbolId, bool>,
    value: &Expression<'_>,
    scope: &Scoping,
) -> Option<bool> {
    if let Expression::StringLiteral(key) = value.get_inner_expression() {
        return key
            .value
            .as_str()
            .map(|key| !crate::playwright_urls::overrides_project_page(key));
    }
    stable_symbol(value, scope).and_then(|id| values.get(&id).copied())
}

pub(super) fn key_status<'s>(
    values: &'s FxHashMap<SymbolId, bool>,
    devices: &'s [SymbolId],
    scope: &'s Scoping,
) -> impl Fn(&Expression<'_>, bool) -> Option<bool> + 's {
    move |value, preset| {
        if preset {
            stable_symbol(value, scope).map(|id| devices.contains(&id))
        } else {
            status(values, value, scope)
        }
    }
}
