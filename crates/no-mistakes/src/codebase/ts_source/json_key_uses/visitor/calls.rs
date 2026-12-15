use super::loaders::{first_arg_module_path, inner_call_span, LoaderOrigin};
use super::{string_literal, Accessor, KeyVisitor};
use oxc_ast::ast::{Argument, CallExpression, Expression, IdentifierReference, ObjectPropertyKind};
use oxc_ast_visit::walk;
use oxc_span::GetSpan;

impl<'a> KeyVisitor<'a, '_> {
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
            _ if self.is_loader_resolve_callee(callee) => {
                if let Some(source) = first_arg_module_path(call) {
                    self.assets.opaque_source(Some(&source));
                    self.uses.resolved_paths.insert(source);
                } else {
                    self.uses.dynamic_loader = true;
                }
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
