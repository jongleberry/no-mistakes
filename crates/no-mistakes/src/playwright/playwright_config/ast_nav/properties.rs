use crate::ast::js_literal;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, PropertyKey};

pub fn property_expression<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
) -> Option<&'a Expression<'a>> {
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        if property.key.is_computed() {
            continue;
        }
        if property_key_name(&property.key).as_deref() == Some(name) {
            return Some(&property.value);
        }
    }
    None
}

fn property_key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) => Some(js_literal(literal).into_owned()),
        _ => None,
    }
}

// An empty list inherits root options. Keep unknown entries so partial callers
// can retain literal siblings without treating an unknown list as absent.
pub fn project_objects<'a>(
    root: &'a ObjectExpression<'a>,
    bindings: &std::collections::BTreeMap<String, &'a Expression<'a>>,
    graph: bool,
) -> Vec<Option<&'a ObjectExpression<'a>>> {
    let (value, inherited) = match lookup(root, bindings, "projects") {
        Property::Value(p, inherited) => (&p.value, inherited),
        Property::Absent => return Vec::new(),
        Property::Unknown(_) | Property::Accessor(_) => return vec![None],
    };
    let Expression::ArrayExpression(array) = value.get_inner_expression() else {
        return vec![None];
    };
    array
        .elements
        .iter()
        .map(|element| {
            let object = array_element_object(element)?;
            // Keep directory accessor failures visible to the literal parser.
            // Graphs use runner semantics for aliases and nested use spreads.
            if inherited
                && !matches!(lookup(object, bindings, "testDir"), Property::Accessor(_))
                && (graph || needs_recovery(object, bindings))
            {
                return None;
            }
            Some(object)
        })
        .collect()
}

pub enum Property<'a> {
    Accessor(oxc_span::Span),
    Absent,
    Unknown(oxc_span::Span),
    Value(&'a oxc_ast::ast::ObjectProperty<'a>, bool),
}

fn needs_recovery<'a>(
    object: &'a ObjectExpression<'a>,
    bindings: &std::collections::BTreeMap<String, &'a Expression<'a>>,
) -> bool {
    object
        .properties
        .iter()
        .any(|p| matches!(p, ObjectPropertyKind::SpreadProperty(_)))
        && [
            "testDir",
            "name",
            "testMatch",
            "testIgnore",
            "use",
            "baseURL",
            "testIdAttribute",
        ]
        .into_iter()
        .any(|key| matches!(lookup(object, bindings, key), Property::Unknown(_)))
}

pub fn lookup<'a>(
    root: &'a ObjectExpression<'a>,
    bindings: &std::collections::BTreeMap<String, &'a Expression<'a>>,
    key: &str,
) -> Property<'a> {
    lookup_skipping(root, bindings, key, &Default::default(), &mut None)
}

pub fn lookup_skipping<'a>(
    root: &'a ObjectExpression<'a>,
    bindings: &std::collections::BTreeMap<String, &'a Expression<'a>>,
    key: &str,
    missing: &std::collections::BTreeSet<u32>,
    unresolved: &mut Option<&'a str>,
) -> Property<'a> {
    // Walk backwards: only the last property that can supply projects matters.
    // Keep an explicit stack so aliases and cyclic spreads cannot recurse.
    let mut stack = vec![(root.span.start, root.properties.iter().rev())];
    let mut visited = std::collections::BTreeSet::new();
    let mut absent = std::collections::BTreeSet::new();
    while let Some((start, properties)) = stack.last_mut() {
        let Some(property) = properties.next() else {
            visited.remove(start);
            absent.insert(*start);
            stack.pop();
            continue;
        };
        match property {
            ObjectPropertyKind::ObjectProperty(p)
                if crate::ast::property_key_name(&p.key).as_deref() == Some(key) =>
            {
                return Property::Value(p, stack.len() > 1);
            }
            ObjectPropertyKind::MethodProperty(p)
                if crate::ast::property_key_name(&p.key).as_deref() == Some(key) =>
            {
                return Property::Accessor(p.span);
            }
            ObjectPropertyKind::ObjectProperty(p)
                if p.key.is_computed() && crate::ast::property_key_name(&p.key).is_none() =>
            {
                return Property::Unknown(p.span);
            }
            ObjectPropertyKind::MethodProperty(p)
                if p.key.is_computed() && crate::ast::property_key_name(&p.key).is_none() =>
            {
                return Property::Unknown(p.span);
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                if missing.contains(&spread.span.start) {
                    continue;
                }
                let mut value = spread.argument.get_inner_expression();
                let mut aliases = std::collections::BTreeSet::new();
                while let Expression::Identifier(id) = value {
                    let Some(next) = bindings.get(id.name.as_str()) else {
                        *unresolved = Some(id.name.as_str());
                        return Property::Unknown(spread.span);
                    };
                    if !aliases.insert(id.name.as_str()) {
                        return Property::Unknown(spread.span);
                    }
                    value = next.get_inner_expression();
                }
                let Expression::ObjectExpression(object) = value else {
                    return Property::Unknown(spread.span);
                };
                if absent.contains(&object.span.start) {
                    continue;
                }
                if !visited.insert(object.span.start) {
                    return Property::Unknown(spread.span);
                }
                stack.push((object.span.start, object.properties.iter().rev()));
            }
            _ => {}
        }
    }
    Property::Absent
}

fn array_element_object<'a>(
    element: &'a oxc_ast::ast::ArrayExpressionElement<'a>,
) -> Option<&'a ObjectExpression<'a>> {
    match element {
        oxc_ast::ast::ArrayExpressionElement::ObjectExpression(object) => Some(object),
        _ => None,
    }
}

pub fn may_override_selection(root: &ObjectExpression<'_>) -> bool {
    root.properties.iter().any(|property| match property {
        ObjectPropertyKind::SpreadProperty(_) => true,
        ObjectPropertyKind::ObjectProperty(p) => p.key.is_computed(),
        ObjectPropertyKind::MethodProperty(p) => p.key.is_computed(),
    })
}
