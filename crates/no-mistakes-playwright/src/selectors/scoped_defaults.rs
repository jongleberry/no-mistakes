use super::values::FileValues;
use oxc_ast::ast::{BindingPattern, Expression, FormalParameters, IdentifierReference};
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};
use oxc_syntax::scope::ScopeFlags;

pub struct ScopedDefault {
    name: String,
    value: String,
    binding_span: Span,
}

/// Static string defaults on function parameters, matched to references by
/// `oxc_semantic` symbol identity so shadowing and earlier reassignments in
/// source order are caught (a write placed after the read is ignored, even
/// when a loop or closure can run it first).
pub struct ScopedDefaults<'s, 'a> {
    defaults: Vec<ScopedDefault>,
    values: &'s FileValues<'a>,
}

impl<'s, 'a> ScopedDefaults<'s, 'a> {
    pub fn collect(values: &'s FileValues<'a>) -> Self {
        let mut visitor = ScopedDefaultVisitor {
            defaults: Vec::new(),
        };
        visitor.visit_program(values.program);
        Self {
            defaults: visitor.defaults,
            values,
        }
    }

    pub fn resolve(&self, identifier: &IdentifierReference<'_>) -> Option<String> {
        if !self
            .defaults
            .iter()
            .any(|default| default.name == identifier.name.as_str())
        {
            return None;
        }
        let semantic = self.values.semantic();
        let reference = identifier.reference_id.get()?;
        let symbol = semantic.scoping().get_reference(reference).symbol_id()?;
        let binding_span = semantic.scoping().symbol_span(symbol);
        let default = self
            .defaults
            .iter()
            .find(|default| default.binding_span == binding_span)?;
        if semantic.scoping().symbol_declarations(symbol).count() > 1
            || semantic.symbol_references(symbol).any(|reference| {
                reference.is_write()
                    && semantic.nodes().kind(reference.node_id()).span().start
                        < identifier.span.start
            })
        {
            return None;
        }
        Some(default.value.clone())
    }
}

struct ScopedDefaultVisitor {
    defaults: Vec<ScopedDefault>,
}

impl<'a> Visit<'a> for ScopedDefaultVisitor {
    fn visit_function(&mut self, function: &oxc_ast::ast::Function<'a>, flags: ScopeFlags) {
        if function.body.is_some() {
            self.collect_function_defaults(&function.params);
        }
        oxc_ast_visit::walk::walk_function(self, function, flags);
    }

    fn visit_arrow_function_expression(
        &mut self,
        arrow: &oxc_ast::ast::ArrowFunctionExpression<'a>,
    ) {
        self.collect_function_defaults(&arrow.params);
        oxc_ast_visit::walk::walk_arrow_function_expression(self, arrow);
    }
}

impl ScopedDefaultVisitor {
    fn collect_function_defaults(&mut self, params: &FormalParameters<'_>) {
        for param in &params.items {
            collect_static_defaults_from_binding(
                &param.pattern,
                param.initializer.as_deref(),
                &mut self.defaults,
            );
        }
    }
}

fn collect_static_defaults_from_binding(
    pattern: &BindingPattern<'_>,
    initializer: Option<&Expression<'_>>,
    defaults: &mut Vec<ScopedDefault>,
) {
    if let (Some((name, binding_span)), Some(value)) = (
        binding_identifier(pattern),
        initializer.and_then(expression_string),
    ) {
        defaults.push(ScopedDefault {
            name,
            value,
            binding_span,
        });
    }

    match pattern {
        BindingPattern::AssignmentPattern(assignment) => {
            if let (Some((name, binding_span)), Some(value)) = (
                binding_identifier(&assignment.left),
                expression_string(&assignment.right),
            ) {
                defaults.push(ScopedDefault {
                    name,
                    value,
                    binding_span,
                });
            }
            collect_static_defaults_from_binding(&assignment.left, None, defaults);
        }
        BindingPattern::ObjectPattern(object) => {
            for property in &object.properties {
                collect_static_defaults_from_binding(&property.value, None, defaults);
            }
        }
        BindingPattern::ArrayPattern(array) => {
            for element in array.elements.iter().filter_map(|e| e.as_binding_pattern()) {
                collect_static_defaults_from_binding(element, None, defaults);
            }
        }
        BindingPattern::BindingIdentifier(_) => {}
    }
}

fn binding_identifier(pattern: &BindingPattern<'_>) -> Option<(String, Span)> {
    match pattern {
        BindingPattern::BindingIdentifier(identifier) => {
            Some((identifier.name.to_string(), identifier.span))
        }
        _ => None,
    }
}

fn expression_string(expression: &Expression<'_>) -> Option<String> {
    match expression {
        Expression::StringLiteral(literal) => Some(crate::ast::js_literal(literal).into_owned()),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
