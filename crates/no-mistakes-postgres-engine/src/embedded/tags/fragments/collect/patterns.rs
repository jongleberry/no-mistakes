//! Carry the selected lexical path into each local introduced by a pattern.
use super::{
    unwrap_ts_wrappers, AssignmentTarget, Binding, BindingPattern, Collector, Expression, Read,
};
use no_mistakes_ts_facts::ast::{for_each_bound_identifier, property_key_name};
use oxc_span::GetSpan;

impl Collector<'_, '_> {
    pub(super) fn assignment_source(
        &mut self,
        assignment: &super::AssignmentExpression<'_>,
    ) -> Option<Binding> {
        if let AssignmentTarget::AssignmentTargetIdentifier(ident) = &assignment.left {
            self.binding(
                self.bindings.binding(ident.name.as_str(), ident.span.start),
                &assignment.right,
            );
            return None;
        }
        let source = Binding::Literal(assignment.left.span().start);
        self.bindings
            .sources
            .insert(source.clone(), super::super::Source::of(&assignment.right));
        self.record((false, source.clone()), &assignment.right);
        Some(source)
    }

    // Keep a link to possible inputs for results that cannot be projected.
    // An input is evidence only if a fragment or import reaches it.
    pub(super) fn operand_sources(&mut self, target: &super::Key, value: &Expression<'_>) {
        let arguments = match value {
            Expression::CallExpression(call) => {
                if let Some(read) = Read::base(&call.callee) {
                    let callee = self.bindings.key(&read).1;
                    if self.bindings.imported.contains(&callee) {
                        self.bindings.inputs.call(&target.1, &callee, &call.callee);
                    } else if matches!(unwrap_ts_wrappers(&call.callee), Expression::StaticMemberExpression(m) if m.property.name == "find")
                    {
                        self.bindings.inputs.selections.insert(target.1.clone());
                    }
                    self.links.push((callee, target.1.clone()));
                }
                &call.arguments
            }
            Expression::NewExpression(new) => &new.arguments,
            Expression::AwaitExpression(awaited) => {
                self.bindings.inputs.awaited(&target.1);
                return self.possible_source(target, &awaited.argument);
            }
            _ => return,
        };
        for argument in arguments {
            if let Some(expr) = argument.as_expression() {
                self.possible_source(target, expr);
            }
        }
    }

    pub(super) fn possible_source(&mut self, target: &super::Key, value: &Expression<'_>) {
        let source = Binding::Literal(value.span().start);
        self.record((false, source.clone()), value);
        self.links.push((source, target.1.clone()));
    }

    pub(super) fn record_write(&mut self, target: &AssignmentTarget<'_>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = target {
            self.assigned(id);
        } else if let Some(member) = target.as_member_expression() {
            let read = Read::of(member.object());
            let name = read
                .as_ref()
                .and_then(|_| member.static_property_name())
                .and_then(|name| name.as_str());
            if let Some(read) = read.or_else(|| Read::base(member.object())) {
                let key = self.bindings.key(&read);
                if name.is_none() && !self.bindings.plain_source(self.write_source.as_ref()) {
                    self.bindings
                        .calls
                        .dynamic_write(key.clone(), target.span().end);
                }
                self.writes
                    .push((key, name.map(str::to_owned), self.write_source.clone()));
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
        // Keep the awaited call's identity until the scope walk establishes
        // whether it is a configured executor. Its SQL inputs are not row data.
        let awaited = match unwrap_ts_wrappers(init) {
            Expression::AwaitExpression(wait) => Some(unwrap_ts_wrappers(&wait.argument)),
            _ => None,
        };
        let start = pattern.span().start;
        if let Some(Expression::CallExpression(call)) = awaited {
            self.bindings.inputs.direct.insert(start, call.span.start);
            self.bindings
                .awaited
                .insert((call.span.start, call.span.end), start);
        } else if let BindingPattern::BindingIdentifier(ident) = pattern {
            self.binding(self.bindings.declaration(ident.span.start), init);
            return;
        }
        let source = Binding::Literal(start);
        self.record((false, source.clone()), init);
        self.project(pattern, source);
    }

    pub(super) fn assigned(&mut self, id: &oxc_ast::ast::IdentifierReference<'_>) {
        let binding = self.bindings.binding(id.name.as_str(), id.span.start);
        if let Some(source) = &self.write_source {
            self.links.push((source.clone(), binding.clone()));
        }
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
            if !matches!(pattern, BindingPattern::BindingIdentifier(_)) {
                self.project(pattern, Binding::Literal(pattern.span().start));
            }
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
                        self.unknown_pattern(&prop.value, &source);
                    }
                }
                if let Some(rest) = &object.rest {
                    self.unknown_pattern(&rest.argument, &source);
                }
            }
            BindingPattern::ArrayPattern(array) => {
                for (index, element) in array.elements.iter().enumerate() {
                    if let Some(item) = element.as_binding_pattern() {
                        self.project(item, source.clone().property(&index.to_string()));
                    }
                }
                if let Some(rest) = &array.rest {
                    self.unknown_pattern(&rest.argument, &source);
                }
            }
        }
    }

    fn unknown_pattern(&mut self, pattern: &BindingPattern<'_>, source: &Binding) {
        for_each_bound_identifier(pattern, &mut |id| {
            let target = self.bindings.declaration(id.span.start);
            self.links.push((source.clone(), target.clone()));
            self.bindings.opaque.insert((false, target));
        });
    }
}
