use super::class_field_values::FieldKind;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{
    AccessorProperty, Argument, CallExpression, Class, Expression, ExpressionStatement,
    MethodDefinition, PropertyDefinition, StaticBlock, StaticMemberExpression,
    TaggedTemplateExpression, ThisExpression,
};
use oxc_ast_visit::{walk, Visit};

pub(super) struct Unproven<'fields> {
    fields: &'fields FxHashMap<String, FieldKind>,
    names: FxHashSet<String>,
    escaped: bool,
}

impl<'fields> Unproven<'fields> {
    pub(super) fn collect(
        class: &Class<'_>,
        fields: &'fields FxHashMap<String, FieldKind>,
    ) -> Option<FxHashSet<String>> {
        let mut uses = Self {
            fields,
            names: FxHashSet::default(),
            escaped: false,
        };
        uses.visit_class_body(&class.body);
        (!uses.escaped).then_some(uses.names)
    }

    fn visit_proven_call<'a>(&mut self, call: &CallExpression<'a>, discarded: bool) -> bool {
        let Some((name, method)) = field_method(&call.callee) else {
            return false;
        };
        let Some(&kind) = self.fields.get(name) else {
            return false;
        };
        if !(non_receiver_result(kind, method, call)
            || (discarded && statement_method(kind, method)))
        {
            return false;
        }
        for argument in &call.arguments {
            self.visit_argument(argument);
        }
        true
    }
}

fn field_method<'n>(callee: &'n Expression<'_>) -> Option<(&'n str, &'n str)> {
    let Expression::StaticMemberExpression(method) = callee.get_inner_expression() else {
        return None;
    };
    let Expression::StaticMemberExpression(field) = method.object.get_inner_expression() else {
        return None;
    };
    Some((direct_field(field)?, method.property.name.as_str()))
}

fn direct_field<'n>(name: &'n StaticMemberExpression<'_>) -> Option<&'n str> {
    matches!(
        name.object.get_inner_expression(),
        Expression::ThisExpression(_)
    )
    .then(|| name.property.name.as_str())
}

impl<'a> Visit<'a> for Unproven<'_> {
    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if let Some(name) = direct_field(member) {
            self.names.insert(name.to_owned());
        } else {
            walk::walk_static_member_expression(self, member);
        }
    }

    fn visit_tagged_template_expression(&mut self, template: &TaggedTemplateExpression<'a>) {
        if let Expression::StaticMemberExpression(member) = template.tag.get_inner_expression() {
            self.escaped |= direct_field(member).is_some();
        }
        walk::walk_tagged_template_expression(self, template);
    }

    fn visit_this_expression(&mut self, _: &ThisExpression) {
        self.escaped = true;
    }

    fn visit_expression_statement(&mut self, statement: &ExpressionStatement<'a>) {
        if let Expression::CallExpression(call) = statement.expression.get_inner_expression() {
            if self.visit_proven_call(call, true) {
                return;
            }
        }
        walk::walk_expression_statement(self, statement);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if !self.visit_proven_call(call, false) {
            walk::walk_call_expression(self, call);
        }
    }

    fn visit_method_definition(&mut self, method: &MethodDefinition<'a>) {
        if !method.r#static {
            walk::walk_method_definition(self, method);
        } else {
            self.visit_decorators(&method.decorators);
            if method.key.is_computed() {
                self.visit_property_key(&method.key);
            }
        }
    }

    fn visit_property_definition(&mut self, property: &PropertyDefinition<'a>) {
        if !property.r#static {
            walk::walk_property_definition(self, property);
        } else {
            self.visit_decorators(&property.decorators);
            if property.key.is_computed() {
                self.visit_property_key(&property.key);
            }
        }
    }

    fn visit_accessor_property(&mut self, accessor: &AccessorProperty<'a>) {
        if !accessor.r#static {
            walk::walk_accessor_property(self, accessor);
        } else {
            self.visit_decorators(&accessor.decorators);
            if accessor.key.is_computed() {
                self.visit_property_key(&accessor.key);
            }
        }
    }

    fn visit_static_block(&mut self, _: &StaticBlock<'a>) {}
}

fn non_receiver_result(kind: FieldKind, method: &str, call: &CallExpression<'_>) -> bool {
    if method == "toString" {
        return true;
    }
    if method == "valueOf" {
        return matches!(
            kind,
            FieldKind::String | FieldKind::Number | FieldKind::Boolean | FieldKind::BigInt
        );
    }
    match kind {
        FieldKind::Number => matches!(method, "toFixed" | "toExponential" | "toPrecision"),
        FieldKind::String => matches!(
            method,
            "split" | "replace" | "replaceAll" | "toUpperCase" | "toLowerCase" | "trim"
        ),
        FieldKind::Array => match method {
            "map" | "filter" | "flatMap" => array_callback_without_receiver(call),
            "flat" | "slice" | "join" => true,
            _ => false,
        },
        FieldKind::Map => matches!(method, "get" | "has"),
        FieldKind::Set => method == "has",
        FieldKind::RegExp => matches!(method, "test" | "exec"),
        _ => false,
    }
}

fn statement_method(kind: FieldKind, method: &str) -> bool {
    match kind {
        FieldKind::Array => matches!(
            method,
            "push" | "pop" | "shift" | "unshift" | "reverse" | "sort" | "splice"
        ),
        FieldKind::Map => matches!(method, "set" | "delete" | "clear"),
        FieldKind::Set => matches!(method, "add" | "delete" | "clear"),
        _ => false,
    }
}

fn array_callback_without_receiver(call: &CallExpression<'_>) -> bool {
    matches!(
        call.arguments.first().and_then(Argument::as_expression).map(Expression::get_inner_expression),
        Some(Expression::ArrowFunctionExpression(arrow))
            if arrow.params.items.len() <= 2 && arrow.params.rest.is_none()
    )
}
