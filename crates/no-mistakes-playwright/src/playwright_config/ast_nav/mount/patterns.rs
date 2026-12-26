use super::super::{lookup, Property};
use super::{BTreeMap, BTreeSet, Expression, Statement};
use oxc_ast::ast::{BindingPattern, Declaration};

/// A binding pattern selects a config in the same way as a member read.
pub(super) fn collect<'a>(
    statements: &'a [Statement<'a>],
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) {
    for statement in statements {
        let vars = match statement {
            Statement::VariableDeclaration(vars) => vars,
            Statement::ExportDeclaration(export) => {
                let Declaration::VariableDeclaration(vars) = &export.declaration else {
                    continue;
                };
                vars
            }
            _ => continue,
        };
        for var in &vars.declarations {
            if let Some(init) = &var.init {
                bind(&var.id, init, bindings);
            }
        }
    }
}

pub(super) fn bind<'a>(
    pattern: &'a BindingPattern<'a>,
    init: &'a Expression<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) {
    let mut pending = vec![(pattern, init)];
    while let Some((pattern, value)) = pending.pop() {
        if let BindingPattern::BindingIdentifier(id) = pattern {
            bindings.insert(id.name.to_string(), value);
            continue;
        }
        let inner = resolve(value, bindings);
        match (pattern, inner) {
            (BindingPattern::ObjectPattern(fields), Expression::ObjectExpression(object)) => {
                for field in &fields.properties {
                    let Some(name) = crate::ast::property_key_name(&field.key) else {
                        continue;
                    };
                    let item = match lookup(object, bindings, &name) {
                        Property::Value(entry, _) => Some(&entry.value),
                        Property::Absent => None,
                        Property::Accessor(_) | Property::Unknown(_) => continue,
                    };
                    pending.extend(selected(&field.value, item, bindings));
                }
            }
            (BindingPattern::ArrayPattern(fields), Expression::ArrayExpression(array)) => {
                for (index, field) in fields.elements.iter().enumerate() {
                    let item = array.elements.get(index);
                    if matches!(
                        item,
                        Some(oxc_ast::ast::ArrayExpressionElement::SpreadElement(_))
                    ) {
                        break;
                    }
                    if let Some(field) = field.as_binding_pattern() {
                        pending.extend(selected(
                            field,
                            item.and_then(|item| item.as_expression()),
                            bindings,
                        ));
                    }
                }
            }
            _ => {}
        }
    }
}

/// Destructuring uses the initializer only for a missing or undefined value.
fn selected<'a>(
    pattern: &'a BindingPattern<'a>,
    value: Option<&'a Expression<'a>>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<(&'a BindingPattern<'a>, &'a Expression<'a>)> {
    if let BindingPattern::AssignmentPattern(default) = pattern {
        let supplied = value.and_then(|expr| supplied(expr, bindings));
        return Some((&default.left, supplied.unwrap_or(&default.right)));
    }
    Some((pattern, value?))
}

pub(super) fn supplied<'a>(
    value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<&'a Expression<'a>> {
    let value = resolve(value, bindings);
    (!value.is_undefined() && !value.is_void()).then_some(value)
}

pub(super) fn resolve<'a>(
    value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> &'a Expression<'a> {
    let mut inner = value.get_inner_expression();
    let mut seen = BTreeSet::new();
    while let Expression::Identifier(id) = inner {
        let Some(next) = bindings
            .get(id.name.as_str())
            .filter(|_| seen.insert(id.name.as_str()))
        else {
            break;
        };
        inner = next.get_inner_expression();
    }
    inner
}
