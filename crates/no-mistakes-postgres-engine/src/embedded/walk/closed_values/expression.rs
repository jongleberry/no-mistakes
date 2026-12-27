use super::{
    assertions, lookup, unwrap_ts_wrappers, Arm, BTreeMap, Expression, NewExpression, Node,
    ObjectPropertyKind, ScopeVisitor, MAX_EMBEDDED_SQL_VARIANTS,
};
use no_mistakes_ts_facts::syntax_helpers::cooked_property_key_name;
fn node(expr: &Expression<'_>, depth: u8) -> Option<Node> {
    if depth == 0 {
        return None;
    }
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(value) => Some(Node::Text(value.value.as_str()?.to_owned())),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => Some(
            Node::Text(template.quasis[0].value.cooked?.as_str()?.to_owned()),
        ),
        Expression::ObjectExpression(object) => {
            let mut fields = BTreeMap::new();
            for property in &object.properties {
                let ObjectPropertyKind::ObjectProperty(property) = property else {
                    return None;
                };
                if property.key.is_computed() {
                    return None;
                }
                let key = cooked_property_key_name(&property.key)?;
                if key == "__proto__" {
                    return None;
                }
                let value = node(&property.value, depth - 1)?;
                if matches!(value, Node::Array(_)) {
                    return None;
                }
                fields.insert(key.to_string(), value);
            }
            Some(Node::Object(fields))
        }
        Expression::ArrayExpression(array) => Some(Node::Array(
            array
                .elements
                .iter()
                .map(|item| node(item.as_expression()?, depth - 1))
                .collect::<Option<_>>()?,
        )),
        _ => None,
    }
}
pub(super) fn expression(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    depth: u8,
) -> Option<Vec<Arm>> {
    if depth == 0 {
        return None;
    }
    let expr = unwrap_ts_wrappers(expr);
    if let Some(node) = node(expr, depth) {
        return Some(vec![Arm {
            node,
            choices: vec![],
            root: None,
            provenance: None,
            type_annotation: false,
        }]);
    }
    match expr {
        Expression::Identifier(id) => lookup(visitor, id.name.as_str())
            .or_else(|| super::imported_record::lookup_import(visitor, id.name.as_str())),
        Expression::StaticMemberExpression(member) if !member.optional => {
            super::parameter_members::recover_member(visitor, member)
                .or_else(|| super::imported_record::lookup_namespace_member(visitor, member))
                .or_else(|| {
                    select(
                        expression(visitor, &member.object, depth - 1)?,
                        vec![Arm {
                            node: Node::Text(member.property.name.to_string()),
                            choices: vec![],
                            root: None,
                            provenance: None,
                            type_annotation: false,
                        }],
                    )
                })
        }
        Expression::ComputedMemberExpression(member) if !member.optional => select(
            expression(visitor, &member.object, depth - 1)?,
            lookup_key(visitor, &member.expression, depth - 1)?,
        ),
        Expression::NewExpression(created) => set_values(visitor, created, depth - 1),
        Expression::CallExpression(call) => assertions::recover(visitor, call, depth),
        _ => None,
    }
}

pub(super) fn set_values(
    visitor: &ScopeVisitor<'_>,
    created: &NewExpression<'_>,
    depth: u8,
) -> Option<Vec<Arm>> {
    let Expression::Identifier(constructor) = unwrap_ts_wrappers(&created.callee) else {
        return None;
    };
    if constructor.name != "Set"
        || !visitor.set_intrinsic_safe
        || visitor.lookup("Set").is_some()
        || created.arguments.len() != 1
    {
        return None;
    }
    let mut values = expression(visitor, created.arguments[0].as_expression()?, depth)?;
    for arm in &mut values {
        match &mut arm.node {
            Node::Array(items) => arm.node = Node::Set(std::mem::take(items)),
            Node::Set(_) => {}
            _ => return None,
        }
    }
    Some(values)
}

pub(super) fn lookup_key(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    depth: u8,
) -> Option<Vec<Arm>> {
    if depth == 0 {
        return None;
    }
    if let Some(index) = super::lookup_keys::literal_index(expr) {
        return Some(vec![index]);
    }
    if let Some(values) = expression(visitor, expr, depth)
        .or_else(|| super::relation::annotated_values(visitor, expr))
    {
        return Some(values);
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let name = id.name.as_str();
    if !visitor.literal_objects.is_text_const(&visitor.scopes, name) {
        return None;
    }
    let text = super::super::imported::constants::identifier_piece(visitor, id)?;
    Some(vec![Arm {
        node: Node::Text(text),
        choices: vec![],
        root: None,
        provenance: None,
        type_annotation: false,
    }])
}

pub(super) fn select(objects: Vec<Arm>, keys: Vec<Arm>) -> Option<Vec<Arm>> {
    let mut result = Vec::new();
    for object in objects {
        for key in &keys {
            if !compatible(&object.choices, &key.choices) {
                continue;
            }
            let selected = match (&object.node, &key.node) {
                (Node::Object(fields), Node::Text(name)) => fields.get(name).cloned(),
                (Node::Object(fields), Node::Index(index)) => {
                    fields.get(&index.to_string()).cloned()
                }
                (Node::Text(text), Node::Index(index)) => {
                    let unit = text.encode_utf16().nth(*index)?;
                    char::from_u32(unit.into()).map(|c| Node::Text(c.to_string()))
                }
                (Node::Array(items), Node::Index(index)) => items.get(*index).cloned(),
                (Node::Array(items), Node::Text(name)) => {
                    let index = name.parse::<usize>().ok()?;
                    (name == &index.to_string())
                        .then(|| items.get(index).cloned())
                        .flatten()
                }
                (Node::ImportedRecord(record), key_node) => {
                    super::imported_record::select_step(record, key_node)
                }
                _ => None,
            }?;
            if result.len() == MAX_EMBEDDED_SQL_VARIANTS {
                return None;
            }
            let mut arm = object.clone();
            arm.node = selected;
            // A record field is a runtime value. The key's type is not.
            arm.type_annotation = false;
            arm.choices.extend(&key.choices);
            result.push(arm);
        }
    }
    (!result.is_empty()).then_some(result)
}
pub(super) fn compatible(left: &[(u64, u32)], right: &[(u64, u32)]) -> bool {
    !left.iter().any(|(id, arm)| {
        right
            .iter()
            .any(|(other, branch)| id == other && arm != branch)
    })
}
