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
    bind_pattern(pattern, init, bindings, false);
}

pub(super) fn bind_pattern<'a>(
    pattern: &'a BindingPattern<'a>,
    init: &'a Expression<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
    parameter: bool,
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
                if let Some(rest) = fields.rest.as_ref().filter(|_| parameter) {
                    if let Some(name) = super::super::binding_identifier_name(&rest.argument) {
                        let excluded: BTreeSet<_> = fields
                            .properties
                            .iter()
                            .filter_map(|field| field_name(&field.key, bindings))
                            .collect();
                        if !excluded.contains("basePath") {
                            bindings.insert(name.to_owned(), inner);
                        }
                        for prop in &object.properties {
                            let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(entry) = prop
                            else {
                                continue;
                            };
                            if let Some(key) = crate::ast::property_key_name(&entry.key) {
                                if !excluded.contains(key.as_ref() as &str) {
                                    bindings.insert(format!("{name}[{key}]"), &entry.value);
                                }
                            }
                        }
                    }
                }
                for field in &fields.properties {
                    let Some(name) = field_name(&field.key, bindings) else {
                        if parameter {
                            opaque(&field.value, inner, bindings);
                        }
                        continue;
                    };
                    let item = match lookup(object, bindings, &name) {
                        Property::Value(entry, _) => Some(&entry.value),
                        Property::Absent => None,
                        Property::Accessor(_) | Property::Unknown(_) => {
                            if parameter {
                                opaque(&field.value, inner, bindings);
                            }
                            continue;
                        }
                    };
                    pending.extend(selected(&field.value, item, bindings));
                }
            }
            (BindingPattern::ArrayPattern(fields), Expression::ArrayExpression(_)) => {
                let array = super::arguments::array(inner, bindings);
                if let Some(rest) = fields.rest.as_ref().filter(|_| parameter) {
                    if let Some(name) = super::super::binding_identifier_name(&rest.argument) {
                        if array.incomplete {
                            opaque(&rest.argument, inner, bindings);
                        }
                        for (index, item) in
                            array.values.iter().skip(fields.elements.len()).enumerate()
                        {
                            if let Some(value) = item {
                                bindings.insert(format!("{name}[{index}]"), value);
                            }
                        }
                    }
                }
                for (index, field) in fields.elements.iter().enumerate() {
                    if let Some(field) = field.as_binding_pattern() {
                        if array.incomplete && index >= array.values.len() {
                            opaque(field, inner, bindings);
                        } else {
                            let item = array.values.get(index).copied().flatten();
                            pending.extend(selected(field, item, bindings));
                        }
                    }
                }
            }
            _ if parameter => opaque(pattern, inner, bindings),
            _ => {}
        }
    }
}

// Keep unresolved bindings distinct from absent values. Only a return
// that actually reads one of these names needs the diagnostic.
fn opaque<'a>(
    pattern: &BindingPattern<'_>,
    value: &'a Expression<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) {
    for id in pattern.get_binding_identifiers() {
        bindings.insert(format!("?{}", id.name), value);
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

fn field_name<'a>(
    key: &'a oxc_ast::ast::PropertyKey<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<String> {
    if let Some(name) = crate::ast::property_key_name(key) {
        return Some(name.into_owned());
    }
    match resolve(key.as_expression()?, bindings) {
        Expression::StringLiteral(literal) => Some(literal.value.as_str()?.to_owned()),
        Expression::NumericLiteral(literal) => Some(literal.value.to_string()),
        _ => None,
    }
}
