use super::{property_key_name, Expression, FxHashMap, Scoping};
/// Only publish unambiguous, top-level writes to the CommonJS globals.
/// An additional use can alias the object or overwrite one of the properties.
pub fn exports<'a, 'b>(
    program: &'b oxc_ast::ast::Program<'a>,
    scope: &Scoping,
) -> Vec<(String, &'b Expression<'a>)> {
    use oxc_ast::ast::{AssignmentTarget, ObjectPropertyKind, Statement};
    let globals = scope.root_unresolved_references();
    let expected: usize = ["exports", "module"]
        .iter()
        .filter_map(|name| globals.get(*name))
        .map(|ids| ids.len())
        .sum();
    if expected == 0 {
        return Vec::new();
    }
    let mut values = FxHashMap::default();
    let mut writes = 0;
    for stmt in &program.body {
        let Statement::ExpressionStatement(stmt) = stmt else {
            continue;
        };
        let Expression::AssignmentExpression(assign) = stmt.expression.get_inner_expression()
        else {
            continue;
        };
        let AssignmentTarget::StaticMemberExpression(member) = &assign.left else {
            continue;
        };
        if !assign.operator.is_assign() {
            continue;
        }
        let object = member.object.get_inner_expression();
        let value = assign.right.get_inner_expression();
        let module = globals.contains_key("module");
        let named = globals.contains_key("exports") && object.is_specific_id("exports")
            || module
                && matches!(object, Expression::StaticMemberExpression(m)
                if m.object.is_specific_id("module") && m.property.name == "exports");
        if named {
            values.insert(member.property.name.to_string(), value);
        } else if module
            && object.is_specific_id("module")
            && member.property.name == "exports"
            && expected == 1
        {
            if let Expression::ObjectExpression(obj) = value {
                for item in &obj.properties {
                    let ObjectPropertyKind::ObjectProperty(prop) = item else {
                        return Vec::new();
                    };
                    let Some(key) =
                        property_key_name(&prop.key).filter(|_| !prop.key.is_computed())
                    else {
                        return Vec::new();
                    };
                    values.insert(key.into_owned(), prop.value.get_inner_expression());
                }
            } else {
                values.insert("*".into(), value);
            }
        } else {
            continue;
        }
        writes += 1;
    }
    if writes != expected {
        return Vec::new();
    }
    let mut entries: Vec<_> = values.into_iter().collect();
    entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    entries
}
