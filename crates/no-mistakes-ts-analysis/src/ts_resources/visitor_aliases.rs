use super::assignment_targets::assignment_target_names;
use super::ResourceVisitor;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, Expression, ObjectExpression, ObjectPropertyKind,
};
use oxc_ast_visit::walk;

impl<'a> ResourceVisitor<'a> {
    pub(super) fn visit_object_expression_impl(&mut self, object: &ObjectExpression<'a>) {
        let start = self.read_arguments.len();
        if let Some(expr) = rollup_replacement_expr(object) {
            self.push_alias_target_url_span(expr);
        }
        self.push_alias_map_replacement_spans(object);
        walk::walk_object_expression(self, object);
        self.read_arguments.truncate(start);
    }

    pub(super) fn visit_assignment_expression_impl(
        &mut self,
        assignment: &AssignmentExpression<'a>,
    ) {
        for name in assignment_target_names(&assignment.left) {
            self.record_reader_reference(&name, assignment.span.start);
            self.invalidate_binding(&name);
        }
        let start = self.read_arguments.len();
        if is_alias_assignment_target(&assignment.left) {
            self.push_alias_entries_spans(&assignment.right);
        }
        walk::walk_assignment_expression(self, assignment);
        self.read_arguments.truncate(start);
    }

    fn push_alias_map_replacement_spans(&mut self, object: &ObjectExpression<'_>) {
        for prop in &object.properties {
            let ObjectPropertyKind::ObjectProperty(prop) = prop else {
                continue;
            };
            if !matches!(
                no_mistakes_ts_facts::ast::property_key_name(&prop.key).as_deref(),
                Some("resolve" | "test")
            ) {
                continue;
            }
            let Expression::ObjectExpression(section) = prop.value.get_inner_expression() else {
                continue;
            };
            for inner in &section.properties {
                if let ObjectPropertyKind::ObjectProperty(inner) = inner {
                    if no_mistakes_ts_facts::ast::property_key_name(&inner.key).as_deref()
                        == Some("alias")
                    {
                        self.push_alias_entries_spans(&inner.value);
                    }
                }
            }
        }
    }

    fn push_alias_entries_spans(&mut self, expr: &Expression<'_>) {
        let Expression::ObjectExpression(map) = expr.get_inner_expression() else {
            return;
        };
        for entry in &map.properties {
            if let ObjectPropertyKind::ObjectProperty(entry) = entry {
                self.push_alias_target_url_span(&entry.value);
            }
        }
    }

    fn push_alias_target_url_span(&mut self, expr: &Expression<'_>) {
        match expr.get_inner_expression() {
            Expression::CallExpression(call) if self.static_file_url_call(call).is_some() => {
                self.read_arguments.push(call.span);
            }
            Expression::StaticMemberExpression(member) if member.property.name == "pathname" => {
                if let Expression::NewExpression(new) = member.object.get_inner_expression() {
                    if self.static_new_module_url(new).is_some() {
                        self.read_arguments.push(new.span);
                    }
                }
            }
            _ => {}
        }
    }
}

fn rollup_replacement_expr<'a>(object: &'a ObjectExpression<'a>) -> Option<&'a Expression<'a>> {
    let mut has_find = false;
    let mut replacement = None;
    for prop in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            return None;
        };
        match no_mistakes_ts_facts::ast::property_key_name(&prop.key)?.as_ref() {
            "find" => has_find = true,
            "replacement" => replacement = Some(&prop.value),
            _ => return None,
        }
    }
    has_find.then_some(replacement).flatten()
}

fn is_alias_assignment_target(target: &AssignmentTarget<'_>) -> bool {
    let AssignmentTarget::StaticMemberExpression(member) = target else {
        return false;
    };
    member.property.name == "alias"
        && matches!(
            member.object.get_inner_expression(),
            Expression::StaticMemberExpression(owner)
                if matches!(owner.property.name.as_str(), "resolve" | "test")
        )
}
