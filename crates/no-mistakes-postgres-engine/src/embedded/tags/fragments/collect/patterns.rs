//! Carry the selected lexical path into each local introduced by a pattern.
use super::{Binding, BindingPattern, Collector};
use no_mistakes_ts_facts::ast::{for_each_bound_identifier, property_key_name};

impl Collector<'_> {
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
