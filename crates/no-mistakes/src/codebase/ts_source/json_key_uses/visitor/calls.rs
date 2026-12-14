use super::loaders::{first_arg_module_path, inner_call_span, module_path, LoaderOrigin};
use super::{string_literal, Accessor, KeyVisitor};
use oxc_ast::ast::*;
use oxc_ast_visit::walk;
use oxc_span::{GetSpan, Span};

impl<'a> KeyVisitor<'a, '_> {
    pub(super) fn note_loader_member_escape(
        &mut self,
        span: Span,
        object: &Expression<'a>,
        property: &str,
    ) {
        if self.captured_factory_member != Some(span) {
            self.uses.dynamic_loader |= matches!(
                self.loaders
                    .member_origin(self.bindings.semantic, object, property),
                Some(LoaderOrigin::Loader | LoaderOrigin::Factory)
            );
        }
    }

    pub(super) fn walk_computed_member(&mut self, member: &ComputedMemberExpression<'a>) {
        if let Some(name) = module_path(&member.expression) {
            if self.direct_callee != Some(member.span) {
                self.note_loader_member_escape(member.span, &member.object, name.as_str());
                if let Some(literal) = string_literal(&member.expression) {
                    self.escape(self.bindings.member(&member.object, literal));
                }
            }
            if string_literal(&member.expression).is_some() {
                self.with_member_object(&member.object, |visitor| {
                    walk::walk_computed_member_expression(visitor, member);
                });
                return;
            }
            if self
                .loaders
                .origin(self.bindings.semantic, &member.object)
                .is_some()
            {
                self.with_loader_member_object(&member.object, |visitor| {
                    walk::walk_computed_member_expression(visitor, member);
                });
                return;
            }
        }
        walk::walk_computed_member_expression(self, member);
    }

    pub(super) fn walk_call(&mut self, call: &CallExpression<'a>) {
        let callee = call.callee.get_inner_expression();
        let mut captured_factory = None;
        match self.loaders.origin(self.bindings.semantic, callee) {
            Some(LoaderOrigin::Loader) => {
                captured_factory = inner_call_span(callee);
                self.escape_module(first_arg_module_path(call).as_deref());
            }
            Some(LoaderOrigin::Factory) if self.captured_factory_call != Some(call.span) => {
                self.uses.dynamic_loader = true;
            }
            _ => {}
        }
        if let Some(accessor) = self.callee(callee) {
            self.call(accessor, call);
        } else {
            let origin = self
                .bindings
                .derived_from(callee)
                .and_then(|(origin, _)| self.callee(origin));
            self.escape(origin);
        }
        let outer = self.direct_callee.replace(callee.span());
        let outer_factory = captured_factory.map(|span| self.captured_factory_call.replace(span));
        walk::walk_call_expression(self, call);
        if let Some(previous) = outer_factory {
            self.captured_factory_call = previous;
        }
        self.direct_callee = outer;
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

    pub(super) fn escape_namespace(&mut self, identifier: &IdentifierReference<'a>) {
        if let Some(source) = self.bindings.namespace_source(identifier) {
            self.uses.opaque_modules.insert(source.to_owned());
        }
    }

    pub(super) fn escape_module(&mut self, source: Option<&str>) {
        self.assets.opaque_source(source);
        if let Some(source) = source {
            self.uses.opaque_modules.insert(source.to_owned());
        } else {
            self.uses.dynamic_loader = true;
        }
    }

    pub(super) fn escape_value(&mut self, identifier: &IdentifierReference<'a>) {
        let accessor = self.bindings.identifier(identifier).or_else(|| {
            let init = self.bindings.local_initializer(identifier)?;
            let (origin, member) = self.bindings.derived_from(init)?;
            let configured = self.index.accessors.contains(identifier.name.as_str());
            (member || configured)
                .then(|| self.callee(origin))
                .flatten()
        });
        self.escape(accessor);
    }

    pub(super) fn callee(&self, expression: &Expression<'a>) -> Option<Accessor> {
        match expression.get_inner_expression() {
            Expression::Identifier(identifier) => self.bindings.identifier(identifier),
            Expression::StaticMemberExpression(member) => self
                .bindings
                .member(&member.object, member.property.name.as_str()),
            Expression::ComputedMemberExpression(member) => self
                .bindings
                .member(&member.object, string_literal(&member.expression)?),
            _ => None,
        }
    }

    pub(super) fn call(&mut self, accessor: Accessor, call: &CallExpression<'a>) {
        let observation = self.uses.accessors.entry(accessor).or_default();
        observation.called = true;
        match call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .and_then(key_argument)
        {
            Some(key) if self.index.keys.contains(key) => {
                observation.keys.insert(key.to_owned());
            }
            Some(_) => {}
            None => observation.dynamic = true,
        }
    }
}

fn key_argument<'a>(expression: &'a Expression<'_>) -> Option<&'a str> {
    let Expression::ObjectExpression(object) = expression.get_inner_expression() else {
        return string_literal(expression);
    };
    let mut id = None;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            // A spread may overwrite a previous id.
            id = None;
            continue;
        };
        match property.key.static_name() {
            Some(name) if name == "id" => id = string_literal(&property.value),
            Some(_) => {}
            None => id = None,
        }
    }
    id
}
