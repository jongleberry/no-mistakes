use super::ResourceVisitor;
use oxc_ast::ast::{
    Class, Expression, MethodDefinition, ObjectMethodProperty, ObjectProperty, PropertyDefinition,
};
use oxc_ast_visit::{walk, Visit};

impl<'a> ResourceVisitor<'a> {
    pub(super) fn visit_default_class(&mut self, scope: String, class: &Class<'a>) {
        self.push_aggregate(
            scope,
            Some(no_mistakes_ts_facts::extract::CallableId(class.span.start)),
        );
        walk::walk_class(self, class);
        self.pop_aggregate();
    }

    pub(super) fn visit_method_definition_impl(&mut self, method: &MethodDefinition<'a>) {
        walk::walk_decorators(self, &method.decorators);
        walk::walk_property_key(self, &method.key);
        let name = no_mistakes_ts_facts::syntax_helpers::static_property_key_name(&method.key)
            .map(std::borrow::Cow::into_owned);
        self.visit_scoped_function(
            self.aggregate_member_scope(name),
            &method.value,
            oxc_syntax::scope::ScopeFlags::empty(),
        );
    }

    pub(super) fn visit_object_property_impl(&mut self, property: &ObjectProperty<'a>) {
        let name = no_mistakes_ts_facts::syntax_helpers::static_property_key_name(&property.key)
            .map(std::borrow::Cow::into_owned);
        match &property.value {
            Expression::FunctionExpression(function) => {
                walk::walk_property_key(self, &property.key);
                self.visit_scoped_function(
                    self.aggregate_member_scope(name),
                    function,
                    oxc_syntax::scope::ScopeFlags::empty(),
                );
            }
            Expression::ArrowFunctionExpression(arrow) => {
                walk::walk_property_key(self, &property.key);
                self.visit_scoped_arrow(self.aggregate_member_scope(name), arrow);
            }
            Expression::ObjectExpression(_) if name.is_some() => {
                walk::walk_property_key(self, &property.key);
                if self.function_stack.is_empty() && !self.aggregate_stack.is_empty() {
                    self.push_aggregate(name.expect("checked above"), None);
                    walk::walk_expression(self, &property.value);
                    self.pop_aggregate();
                } else {
                    self.push_function(
                        name,
                        no_mistakes_ts_facts::extract::CallableId(property.span.start),
                    );
                    walk::walk_expression(self, &property.value);
                    self.pop_function();
                }
            }
            _ => walk::walk_object_property(self, property),
        }
    }

    pub(super) fn visit_object_method_property_impl(
        &mut self,
        property: &ObjectMethodProperty<'a>,
    ) {
        walk::walk_property_key(self, &property.key);
        let name = no_mistakes_ts_facts::syntax_helpers::static_property_key_name(&property.key)
            .map(std::borrow::Cow::into_owned);
        self.visit_scoped_function(
            self.aggregate_member_scope(name),
            &property.value,
            oxc_syntax::scope::ScopeFlags::empty(),
        );
    }

    pub(super) fn visit_property_definition_impl(&mut self, property: &PropertyDefinition<'a>) {
        let name = no_mistakes_ts_facts::syntax_helpers::static_property_key_name(&property.key)
            .map(std::borrow::Cow::into_owned);
        self.walk_property_definition_prefix(property);
        match property.value.as_ref() {
            Some(Expression::FunctionExpression(function)) => {
                self.visit_scoped_function(
                    self.aggregate_member_scope(name),
                    function,
                    oxc_syntax::scope::ScopeFlags::empty(),
                );
            }
            Some(Expression::ArrowFunctionExpression(arrow)) => {
                self.visit_scoped_arrow(self.aggregate_member_scope(name), arrow);
            }
            Some(value) => {
                self.visit_field_value(property.r#static, value);
            }
            None => {}
        }
    }

    pub(super) fn visit_field_value(&mut self, is_static: bool, value: &Expression<'a>) {
        let constructor = self
            .aggregate_owner_id()
            .filter(|_| !is_static && self.function_stack.is_empty());
        if let Some(id) = constructor {
            self.push_function(Some(self.aggregate_stack.join("/")), id);
        }
        self.visit_expression(value);
        if constructor.is_some() {
            self.pop_function();
        }
    }

    fn walk_property_definition_prefix(&mut self, property: &PropertyDefinition<'a>) {
        walk::walk_decorators(self, &property.decorators);
        walk::walk_property_key(self, &property.key);
        if let Some(annotation) = &property.type_annotation {
            walk::walk_ts_type_annotation(self, annotation);
        }
    }
}
