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
        match (pattern, inner) {
            (BindingPattern::ObjectPattern(fields), Expression::ObjectExpression(object)) => {
                for field in &fields.properties {
                    let Some(name) = crate::ast::property_key_name(&field.key) else {
                        continue;
                    };
                    if let Property::Value(entry, _) = lookup(object, bindings, &name) {
                        pending.push((&field.value, &entry.value));
                    }
                }
            }
            (BindingPattern::ArrayPattern(fields), Expression::ArrayExpression(array)) => {
                for (field, item) in fields.elements.iter().zip(&array.elements) {
                    let Some(item) = item.as_expression() else {
                        break;
                    };
                    if let Some(field) = field.as_binding_pattern() {
                        pending.push((field, item));
                    }
                }
            }
            _ => {}
        }
    }
}
