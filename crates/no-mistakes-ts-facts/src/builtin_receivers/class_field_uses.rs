use super::{tables::PRESERVING, values::ARRAY_CALLBACKS};
use crate::fx::FxHashSet;
use oxc_ast::ast::*;
use oxc_ast_visit::{walk, Visit};

#[derive(Default)]
pub(super) struct Unproven {
    names: FxHashSet<String>,
    escaped: bool,
}

impl Unproven {
    pub(super) fn collect(class: &Class<'_>) -> Option<Self> {
        let mut uses = Self::default();
        uses.visit_class_body(&class.body);
        (!uses.escaped).then_some(uses)
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.names.contains(name)
    }
}

fn direct_field<'n>(name: &'n StaticMemberExpression<'_>) -> Option<&'n str> {
    matches!(
        name.object.get_inner_expression(),
        Expression::ThisExpression(_)
    )
    .then(|| name.property.name.as_str())
}

impl<'a> Visit<'a> for Unproven {
    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if let Some(name) = direct_field(member) {
            self.names.insert(name.to_owned());
        } else {
            walk::walk_static_member_expression(self, member);
        }
    }

    fn visit_this_expression(&mut self, _: &ThisExpression) {
        self.escaped = true;
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Expression::StaticMemberExpression(method) = call.callee.get_inner_expression() {
            if let Expression::StaticMemberExpression(field) = method.object.get_inner_expression()
            {
                if direct_field(field).is_some() && builtin_method(method.property.name.as_str()) {
                    for argument in &call.arguments {
                        self.visit_argument(argument);
                    }
                    return;
                }
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_method_definition(&mut self, method: &MethodDefinition<'a>) {
        if !method.r#static {
            walk::walk_method_definition(self, method);
        }
    }

    fn visit_property_definition(&mut self, property: &PropertyDefinition<'a>) {
        if !property.r#static {
            walk::walk_property_definition(self, property);
        }
    }

    fn visit_static_block(&mut self, _: &StaticBlock<'a>) {}
}

fn builtin_method(method: &str) -> bool {
    PRESERVING.contains(&method)
        || ARRAY_CALLBACKS.contains(&method)
        || matches!(
            method,
            "push"
                | "pop"
                | "shift"
                | "unshift"
                | "toFixed"
                | "add"
                | "get"
                | "has"
                | "delete"
                | "clear"
                | "test"
                | "exec"
                | "valueOf"
        )
}
