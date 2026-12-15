use super::loaders::{
    inner_call_span, inner_loader_span, member_parts, static_property_name, LoaderOrigin,
};
use super::{string_literal, KeyVisitor};
use oxc_ast::ast::{
    BinaryExpression, BinaryOperator, ComputedMemberExpression, Expression, StaticMemberExpression,
    UnaryExpression, UnaryOperator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};

impl<'a> KeyVisitor<'a, '_> {
    pub(super) fn note_loader_member_escape(
        &mut self,
        span: Span,
        object: &Expression<'a>,
        property: &str,
    ) {
        if self.captured_loader_expr != Some(span) {
            self.uses.dynamic_loader |= matches!(
                self.loaders
                    .member_origin(self.bindings.semantic, object, property),
                Some(LoaderOrigin::Loader | LoaderOrigin::Factory)
            );
        }
    }

    pub(super) fn is_loader_resolve_callee(&mut self, callee: &Expression<'a>) -> bool {
        let Some((object, property)) = member_parts(self.bindings.semantic, callee) else {
            return false;
        };
        property == "resolve"
            && self.loaders.origin(self.bindings.semantic, object) == Some(LoaderOrigin::Loader)
    }

    pub(super) fn walk_binary(&mut self, expr: &BinaryExpression<'a>) {
        if matches!(
            expr.operator,
            BinaryOperator::Equality
                | BinaryOperator::Inequality
                | BinaryOperator::StrictEquality
                | BinaryOperator::StrictInequality
        ) {
            self.with_optional_main_object(true, &expr.left, |v| v.visit_expression(&expr.left));
            self.with_optional_main_object(true, &expr.right, |v| v.visit_expression(&expr.right));
        } else {
            walk::walk_binary_expression(self, expr);
        }
    }

    pub(super) fn walk_unary(&mut self, expr: &UnaryExpression<'a>) {
        if matches!(
            expr.operator,
            UnaryOperator::LogicalNot | UnaryOperator::Typeof | UnaryOperator::Void
        ) {
            self.with_optional_main_object(true, &expr.argument, |visitor| {
                walk::walk_unary_expression(visitor, expr);
            });
        } else {
            walk::walk_unary_expression(self, expr);
        }
    }

    pub(super) fn walk_static_member(&mut self, member: &StaticMemberExpression<'a>) {
        let property = member.property.name.as_str();
        if self.direct_callee != Some(member.span) {
            self.note_loader_member_escape(member.span, &member.object, property);
            self.escape(self.bindings.member(&member.object, property));
        }
        let exempt = self.is_exempt_loader_member(member.span, &member.object, property);
        self.with_optional_main_object(is_safe_main_property(property), &member.object, |v| {
            v.with_optional_loader_receiver(exempt, &member.object, |visitor| {
                visitor.with_member_object(&member.object, |visitor| {
                    walk::walk_static_member_expression(visitor, member);
                });
            });
        });
    }

    pub(super) fn walk_computed_member(&mut self, member: &ComputedMemberExpression<'a>) {
        let Some(name) = static_property_name(self.bindings.semantic, &member.expression) else {
            if self
                .loaders
                .origin(self.bindings.semantic, &member.object)
                .is_some()
            {
                self.uses.dynamic_loader = true;
            }
            walk::walk_computed_member_expression(self, member);
            return;
        };
        if self.direct_callee != Some(member.span) {
            self.note_loader_member_escape(member.span, &member.object, name.as_str());
            if let Some(literal) = string_literal(&member.expression) {
                self.escape(self.bindings.member(&member.object, literal));
            }
        }
        let exempt = self.is_exempt_loader_member(member.span, &member.object, name.as_str());
        self.with_optional_main_object(
            is_safe_main_property(name.as_str()),
            &member.object,
            |visitor| {
                visitor.with_optional_loader_receiver(exempt, &member.object, |visitor| {
                    visitor.walk_computed_object(member);
                });
            },
        );
    }

    fn walk_computed_object(&mut self, member: &ComputedMemberExpression<'a>) {
        if string_literal(&member.expression).is_some() {
            self.with_member_object(&member.object, |visitor| {
                walk::walk_computed_member_expression(visitor, member);
            });
        } else if self
            .loaders
            .origin(self.bindings.semantic, &member.object)
            .is_some()
        {
            self.with_loader_member_object(&member.object, |visitor| {
                walk::walk_computed_member_expression(visitor, member);
            });
        } else {
            walk::walk_computed_member_expression(self, member);
        }
    }

    fn is_exempt_loader_member(
        &mut self,
        span: Span,
        object: &Expression<'a>,
        property: &str,
    ) -> bool {
        ((property == "main" && self.safe_main_expr == Some(span))
            || (property == "resolve" && self.direct_callee == Some(span)))
            && self.loaders.origin(self.bindings.semantic, object) == Some(LoaderOrigin::Loader)
    }

    pub(super) fn with_optional_main_object(
        &mut self,
        allow: bool,
        object: &Expression<'a>,
        visit: impl FnOnce(&mut Self),
    ) {
        if !allow {
            visit(self);
            return;
        }
        let outer = self.safe_main_expr.replace(inner_loader_span(object));
        visit(self);
        self.safe_main_expr = outer;
    }

    fn with_optional_loader_receiver(
        &mut self,
        exempt: bool,
        object: &Expression<'a>,
        visit: impl FnOnce(&mut Self),
    ) {
        if !exempt {
            visit(self);
            return;
        }
        let outer_expr = self.captured_loader_expr.replace(inner_loader_span(object));
        let outer_call =
            inner_call_span(object).map(|span| self.captured_factory_call.replace(span));
        visit(self);
        if let Some(previous) = outer_call {
            self.captured_factory_call = previous;
        }
        self.captured_loader_expr = outer_expr;
    }

    pub(super) fn with_member_object(
        &mut self,
        object: &Expression<'a>,
        visit: impl FnOnce(&mut Self),
    ) {
        let outer = self
            .member_object
            .replace(object.get_inner_expression().span());
        visit(self);
        self.member_object = outer;
    }

    pub(super) fn with_loader_member_object(
        &mut self,
        object: &Expression<'a>,
        visit: impl FnOnce(&mut Self),
    ) {
        let outer = self
            .loader_member_object
            .replace(object.get_inner_expression().span());
        visit(self);
        self.loader_member_object = outer;
    }
}
fn is_safe_main_property(property: &str) -> bool {
    matches!(property, "require" | "filename" | "id" | "path" | "loaded")
}
