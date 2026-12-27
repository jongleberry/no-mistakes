//! Carry the selected lexical path into each local introduced by a pattern.
use super::{
    unwrap_ts_wrappers, AssignmentTarget, Binding, BindingPattern, Collector, Expression, Read,
};
use no_mistakes_ts_facts::ast::{for_each_bound_identifier, property_key_name};
use oxc_span::GetSpan;

impl Collector<'_> {
    pub(super) fn record_write(&mut self, target: &AssignmentTarget<'_>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = target {
            self.assigned(id);
        } else if let Some(member) = target.as_member_expression() {
            if let Some(read) = Read::of(member.object()) {
                let name = member.static_property_name().and_then(|name| name.as_str());
                self.writes
                    .push((self.bindings.key(&read), name.map(str::to_owned)));
            }
        }
    }

    pub(super) fn binding(&mut self, binding: Binding, init: &Expression<'_>) {
        self.record((false, binding.clone()), init);
        match unwrap_ts_wrappers(init) {
            Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_) => {
                self.helper_names
                    .insert(unwrap_ts_wrappers(init).span().start, binding);
            }
            Expression::Identifier(ident) => {
                let source = self.bindings.binding(ident.name.as_str(), ident.span.start);
                self.alias_function(binding, (true, source));
            }
            _ => {}
        }
    }

    pub(super) fn initialize(&mut self, pattern: &BindingPattern<'_>, init: &Expression<'_>) {
        if let BindingPattern::BindingIdentifier(ident) = pattern {
            self.binding(self.bindings.declaration(ident.span.start), init);
        } else {
            let source = Binding::Literal(pattern.span().start);
            self.record((false, source.clone()), init);
            self.project(pattern, source);
        }
    }

    pub(super) fn assigned(&mut self, id: &oxc_ast::ast::IdentifierReference<'_>) {
        let binding = self.bindings.binding(id.name.as_str(), id.span.start);
        self.bindings.opaque.insert((false, binding.clone()));
        self.bindings.opaque.insert((true, binding));
    }

    pub(super) fn record_parameters(&mut self, params: &oxc_ast::ast::FormalParameters<'_>) {
        let patterns = params
            .items
            .iter()
            .map(|param| &param.pattern)
            .chain(params.rest.iter().map(|rest| &rest.rest.argument));
        for pattern in patterns {
            for_each_bound_identifier(pattern, &mut |id| {
                let binding = self.bindings.declaration(id.span.start);
                self.bindings.parameters.insert(binding);
            });
        }
    }

    pub(super) fn project(&mut self, pattern: &BindingPattern<'_>, source: Binding) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                let target = self.bindings.declaration(id.span.start);
                self.bindings
                    .aliases
                    .entry((false, target))
                    .or_default()
                    .push((false, source));
            }
            BindingPattern::AssignmentPattern(default) => {
                // The ordinary pattern visitor records the default alternative.
                self.project(&default.left, source);
            }
            BindingPattern::ObjectPattern(object) => {
                for prop in &object.properties {
                    if let Some(name) = property_key_name(&prop.key) {
                        self.project(&prop.value, source.clone().property(&name));
                    } else {
                        self.unknown_pattern(&prop.value);
                    }
                }
                if let Some(rest) = &object.rest {
                    self.unknown_pattern(&rest.argument);
                }
            }
            BindingPattern::ArrayPattern(array) => {
                for (index, element) in array.elements.iter().enumerate() {
                    if let Some(item) = element.as_binding_pattern() {
                        self.project(item, source.clone().property(&index.to_string()));
                    }
                }
                if let Some(rest) = &array.rest {
                    self.unknown_pattern(&rest.argument);
                }
            }
        }
    }

    fn unknown_pattern(&mut self, pattern: &BindingPattern<'_>) {
        for_each_bound_identifier(pattern, &mut |id| {
            let target = self.bindings.declaration(id.span.start);
            self.bindings.opaque.insert((false, target));
        });
    }
}
