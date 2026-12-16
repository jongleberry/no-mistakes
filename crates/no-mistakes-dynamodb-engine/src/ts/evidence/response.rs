use super::unwrap_ast;
use oxc_ast::ast::{AssignmentExpression, AssignmentOperator, Expression, ObjectPropertyKind};

// Later properties win. A computed key or a different spread can overwrite
// the cursor, so only keep the binding when the last possible source is self.
pub(super) fn preserves_cursor(assignment: &AssignmentExpression<'_>, name: &str) -> bool {
    let Expression::ObjectExpression(obj) = unwrap_ast(&assignment.right) else {
        return false;
    };
    if assignment.operator != AssignmentOperator::Assign {
        return false;
    }
    for prop in obj.properties.iter().rev() {
        match prop {
            ObjectPropertyKind::SpreadProperty(spread) => {
                return matches!(unwrap_ast(&spread.argument), Expression::Identifier(id) if id.name == name);
            }
            ObjectPropertyKind::MethodProperty(_) => return false,
            ObjectPropertyKind::ObjectProperty(p) => {
                if !matches!(p.key.static_name().as_ref().and_then(|key| key.as_str()), Some(key) if !matches!(key, "LastEvaluatedKey" | "UnprocessedItems" | "UnprocessedKeys"))
                {
                    return false;
                }
            }
        }
    }
    false
}

pub(super) fn request_items(expr: &Expression<'_>) -> Option<String> {
    let Expression::AwaitExpression(a) = unwrap_ast(expr) else {
        return None;
    };
    let Expression::CallExpression(c) = unwrap_ast(&a.argument) else {
        return None;
    };
    let Expression::NewExpression(n) = c.arguments.first()?.as_expression()? else {
        return None;
    };
    let Expression::ObjectExpression(obj) = n.arguments.first()?.as_expression()? else {
        return None;
    };
    obj.properties.iter().find_map(|prop| {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            return None;
        };
        if p.key.static_name()?.as_str() != Some("RequestItems") {
            return None;
        }
        let Expression::Identifier(id) = unwrap_ast(&p.value) else {
            return None;
        };
        Some(id.name.to_string())
    })
}

impl super::Evidence {
    pub(super) fn record_request(&mut self, start: u32, expr: &Expression<'_>) {
        self.responses.entry(start).or_default().request = request_items(expr).map(|name| {
            let scope = self.scopes.get(&name).copied();
            (name, scope)
        });
    }
    // A write target does not read the original cursor. Once replaced, the
    // current object no longer proves that returning it propagates the key.
    pub(super) fn cursor_write(&mut self, member: &oxc_ast::ast::MemberExpression<'_>) -> bool {
        if member
            .static_property_name()
            .is_some_and(|key| key.as_str() != Some("LastEvaluatedKey"))
        {
            return false;
        }
        let Some(r) = self.response(member.object()) else {
            return false;
        };
        r.cursor_removed = true;
        true
    }
}

// Save only names declared by this block. Assignments to outer bindings
// must still invalidate their retry evidence after this block exits.
pub(super) fn enter_block(
    block: &oxc_ast::ast::BlockStatement<'_>,
    subsets: &mut rustc_hash::FxHashMap<String, u32>,
    scopes: &mut rustc_hash::FxHashMap<String, u32>,
) -> Vec<(String, Option<u32>)> {
    let mut shadowed = Vec::new();
    for stmt in &block.body {
        if let oxc_ast::ast::Statement::VariableDeclaration(decl) = stmt {
            if decl.kind.is_lexical() {
                for binding in &decl.declarations {
                    for id in binding.id.get_binding_identifiers() {
                        scopes.insert(id.name.to_string(), id.span.start);
                        shadowed.push((id.name.to_string(), subsets.remove(id.name.as_str())));
                    }
                }
            }
        }
    }
    shadowed
}

pub(super) fn mark_read(r: &mut super::Response, property: &str) {
    match property {
        "Items" => r.items = true,
        "LastEvaluatedKey" if !r.cursor_removed => r.token = true,
        "UnprocessedItems" | "UnprocessedKeys" => r.unprocessed = true,
        _ => {}
    }
}
