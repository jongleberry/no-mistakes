use super::super::{lookup, Property};
use super::{BTreeMap, BTreeSet, Expression, Statement};
use oxc_ast::ast::{BindingPattern, Declaration};

use crate::playwright_config::writes::MountWrites;
use oxc_span::GetSpan;
mod rest;
mod supplied;
pub(super) use rest::{bind_rest, rest_changed};
pub(super) use supplied::{maybe_undefined, possible_default, supplied};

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
    bind_pattern(pattern, init, bindings, None);
}

pub(super) fn bind_pattern<'a>(
    pattern: &'a BindingPattern<'a>,
    init: &'a Expression<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
    written: Option<&MountWrites>,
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
                if let Some(rest) = fields.rest.as_ref().filter(|_| written.is_some()) {
                    if let Some(name) = super::super::binding_identifier_name(&rest.argument) {
                        let excluded: BTreeSet<_> = fields
                            .properties
                            .iter()
                            .filter_map(|field| field_name(&field.key, bindings))
                            .collect();
                        if written.is_some_and(|w| {
                            w.tracked_keys().iter().any(|key| !excluded.contains(*key))
                        }) {
                            bindings.insert(name.to_owned(), inner);
                        }
                        // Keep the source for later member reads so the regular
                        // lookup resolves spreads and property precedence.
                        bindings.insert(format!("...{name}"), inner);
                        for key in excluded {
                            bindings.insert(format!("!{name}[{key}]"), inner);
                        }
                    }
                }
                for field in &fields.properties {
                    let Some(name) = field_name(&field.key, bindings) else {
                        if written.is_some() {
                            opaque(&field.value, inner, bindings);
                        }
                        continue;
                    };
                    if written.is_some_and(|w| {
                        w.changed_initializer(inner.span().start, &[Some(name.clone())])
                    }) {
                        opaque(&field.value, inner, bindings);
                        continue;
                    }
                    let item = match lookup(object, bindings, &name) {
                        Property::Value(entry, _) => Some(&entry.value),
                        Property::Absent => None,
                        Property::Accessor(_) | Property::Unknown(_) => {
                            if written.is_some() {
                                opaque(&field.value, inner, bindings);
                            }
                            continue;
                        }
                    };
                    pending.extend(selected(&field.value, item, bindings, written));
                }
            }
            (BindingPattern::ArrayPattern(fields), Expression::ArrayExpression(literal)) => {
                let array = super::arguments::array(literal, bindings, written);
                if let Some(rest) = fields.rest.as_ref().filter(|_| written.is_some()) {
                    if let Some(name) = super::super::binding_identifier_name(&rest.argument) {
                        bindings.insert(format!("@{name}:{}", fields.elements.len()), inner);
                    }
                    if array.incomplete {
                        opaque(&rest.argument, inner, bindings);
                    } else {
                        bind_rest(
                            &rest.argument,
                            array
                                .values
                                .get(fields.elements.len()..)
                                .unwrap_or_default(),
                            bindings,
                            written,
                        );
                    }
                }
                for (index, field) in fields.elements.iter().enumerate() {
                    if let Some(field) = field.as_binding_pattern() {
                        if (array.incomplete && index >= array.values.len())
                            || written.is_some_and(|w| {
                                w.changed_initializer(
                                    inner.span().start,
                                    &[Some(index.to_string())],
                                )
                            })
                        {
                            opaque(field, inner, bindings);
                        } else {
                            let item = array.values.get(index).copied().flatten();
                            pending.extend(selected(field, item, bindings, written));
                        }
                    }
                }
            }
            _ if written.is_some() => opaque(pattern, inner, bindings),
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

use supplied::selected;

pub(super) fn resolve<'a>(
    value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> &'a Expression<'a> {
    let mut inner = super::arguments::captured(value, bindings).get_inner_expression();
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
