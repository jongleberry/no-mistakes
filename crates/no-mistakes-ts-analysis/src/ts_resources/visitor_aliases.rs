use super::ResourceVisitor;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_ast_visit::walk;

impl<'a> ResourceVisitor<'a> {
    pub(super) fn visit_object_expression_impl(&mut self, object: &ObjectExpression<'a>) {
        let start = self.read_arguments.len();
        self.push_alias_replacement_url_spans(object);
        walk::walk_object_expression(self, object);
        self.read_arguments.truncate(start);
    }

    fn push_alias_replacement_url_spans(&mut self, object: &ObjectExpression<'_>) {
        self.push_rollup_alias_replacement_span(object);
        self.push_alias_map_replacement_spans(object);
    }

    fn push_rollup_alias_replacement_span(&mut self, object: &ObjectExpression<'_>) {
        let mut has_find = false;
        let mut replacement = None;
        for prop in &object.properties {
            let ObjectPropertyKind::ObjectProperty(prop) = prop else {
                return;
            };
            let Some(name) = no_mistakes_ts_facts::ast::property_key_name(&prop.key) else {
                return;
            };
            match name.as_ref() {
                "find" => has_find = true,
                "replacement" => replacement = Some(&prop.value),
                "customResolver" => {}
                _ => return,
            }
        }
        if has_find {
            if let Some(expr) = replacement {
                self.push_file_url_call_span(expr);
            }
        }
    }

    fn push_alias_map_replacement_spans(&mut self, object: &ObjectExpression<'_>) {
        for prop in &object.properties {
            let ObjectPropertyKind::ObjectProperty(prop) = prop else {
                continue;
            };
            let Some(name) = no_mistakes_ts_facts::ast::property_key_name(&prop.key) else {
                continue;
            };
            if !matches!(name.as_ref(), "resolve" | "test") {
                continue;
            }
            let Expression::ObjectExpression(section) = prop.value.get_inner_expression() else {
                continue;
            };
            for inner in &section.properties {
                let ObjectPropertyKind::ObjectProperty(inner) = inner else {
                    continue;
                };
                if no_mistakes_ts_facts::ast::property_key_name(&inner.key).as_deref()
                    != Some("alias")
                {
                    continue;
                }
                let Expression::ObjectExpression(map) = inner.value.get_inner_expression() else {
                    continue;
                };
                for entry in &map.properties {
                    if let ObjectPropertyKind::ObjectProperty(entry) = entry {
                        self.push_file_url_call_span(&entry.value);
                    }
                }
            }
        }
    }

    fn push_file_url_call_span(&mut self, expr: &Expression<'_>) {
        if let Expression::CallExpression(call) = expr.get_inner_expression() {
            if self.static_file_url_call(call).is_some() {
                self.read_arguments.push(call.span);
            }
        }
    }
}
