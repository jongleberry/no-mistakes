use super::{
    simple_callee_name, visit_tagged_template_expression_with_imports, walk, BindingPattern,
    CallExpression, Expression, FxHashMap, ImportCollector, TaggedTemplateExpression, ValueCall,
    ValueExpression,
};

#[path = "text_origin_facts.rs"]
pub(super) mod origins;
#[path = "returned_holes.rs"]
mod returned_holes;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaggedTemplateInfo {
    pub member_unchanged: bool,
    pub literal_arguments: Vec<usize>,
    pub opaque_parameter_defaults: Vec<usize>,
    pub origins: Option<std::sync::Arc<origins::TextOrigins>>,
}

pub(super) fn tag_offset(tagged: &TaggedTemplateExpression<'_>) -> u32 {
    if simple_callee_name(&tagged.tag).is_some() {
        tagged.span.start
    } else {
        tagged.quasi.span.start
    }
}
impl ImportCollector {
    pub(super) fn note_text_parameter_default(
        &mut self,
        first: usize,
        parameter: &oxc_ast::ast::FormalParameter<'_>,
        value: &ValueExpression,
    ) {
        let initializer = match &parameter.pattern {
            BindingPattern::AssignmentPattern(assignment) => Some(&assignment.right),
            _ => parameter.initializer.as_deref(),
        };
        if let Some(initializer) = initializer {
            self.note_opaque_text_default(first, initializer, value);
            self.note_parameter_default_origin(first, initializer, value);
        }
    }

    pub(super) fn note_opaque_text_default(
        &mut self,
        first: usize,
        initializer: &Expression<'_>,
        value: &ValueExpression,
    ) {
        if matches!(value, ValueExpression::Unknown) && !literal_argument(initializer) {
            self.opaque_text_parameter_defaults
                .extend(first..self.value_flow.parameters.len());
        }
    }

    pub(super) fn finalize_text_parameter_defaults(&mut self) {
        let mut indices: Vec<_> = self
            .opaque_text_parameter_defaults
            .iter()
            .copied()
            .collect();
        indices.sort_unstable();
        if self.collect_identifier_provenance {
            self.value_flow.identifier_text_origins = self
                .text_origins
                .identifier_scalars()
                .map(std::sync::Arc::new);
        }
        let origins = std::sync::Arc::new(std::mem::take(&mut self.text_origins));
        // The scalar projection retains only composed first arguments. A helper
        // may instead receive a literal identifier at any argument position.
        if !self.value_flow.identifiers.parameter_holes.is_empty() {
            self.value_flow.identifiers.helper_arguments = Some(std::sync::Arc::clone(&origins));
        }
        for info in self.value_flow.tagged_templates.values_mut() {
            info.opaque_parameter_defaults.clone_from(&indices);
            info.origins = Some(std::sync::Arc::clone(&origins));
        }
    }

    pub(in super::super) fn visit_value_tagged(&mut self, tagged: &TaggedTemplateExpression<'_>) {
        self.record_value_tagged(tagged);
        let before = self.function_calls.len();
        visit_tagged_template_expression_with_imports(self, tagged);
        self.record_per_item_invocations(before);
        walk::walk_tagged_template_expression(self, tagged);
    }

    pub(in super::super) fn record_value_tagged(&mut self, tagged: &TaggedTemplateExpression<'_>) {
        if !self.collect_value_flow {
            return;
        }
        self.value_flow.tagged_templates.insert(
            (tag_offset(tagged), tagged.span.end),
            TaggedTemplateInfo {
                member_unchanged: false,
                origins: None,
                opaque_parameter_defaults: Vec::new(),
                literal_arguments: tagged
                    .quasi
                    .expressions
                    .iter()
                    .enumerate()
                    .filter_map(|(index, value)| literal_argument(value).then_some(index + 1))
                    .collect(),
            },
        );
        let mut arguments = vec![ValueExpression::Unknown];
        arguments.extend(
            tagged
                .quasi
                .expressions
                .iter()
                .map(|value| self.value_expression(value)),
        );
        let context = self.current_function_id();
        let offset = tag_offset(tagged);
        if self.deferred_field_owner == Some(context) {
            self.value_flow.deferred_calls.insert(offset);
        }
        let value_call = ValueCall {
            context,
            offset,
            end: tagged.span.end,
            source_callee: simple_callee_name(&tagged.tag)
                .unwrap_or_else(|| "<unknown>".to_string()),
            callee: self.value_expression(&tagged.tag),
            arguments: std::sync::Arc::new(arguments),
            last_argument_literal: false,
            bound: false,
            spread_at: None,
            once: false,
            repeated: self.repeat_depth > self.call_repeat_base,
        };
        self.value_flow.calls.push(std::sync::Arc::new(value_call));
    }
}

pub(super) fn literal_argument(value: &Expression<'_>) -> bool {
    match crate::syntax_helpers::unwrap_ts_wrappers(value) {
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BigIntLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_) => true,
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        _ => false,
    }
}

impl ImportCollector {
    /// `Unknown` also stands for literals, so only a non-literal one marks the owner opaque.
    pub(super) fn note_opaque_identifier_return(
        &mut self,
        owner: super::CallableId,
        expression: Option<&Expression<'_>>,
        value: &ValueExpression,
    ) {
        if !self.collect_identifier_provenance {
            return;
        }
        let raw = expression.map(crate::syntax_helpers::unwrap_ts_wrappers);
        if let Some(Expression::TemplateLiteral(template)) = raw {
            if !template.expressions.is_empty()
                && template
                    .quasis
                    .iter()
                    .all(|part| part.value.cooked.is_some())
            {
                self.note_parameter_holes(
                    owner,
                    template,
                    raw.and_then(|expr| origins::origin(expr, value)),
                );
            }
        }
        if let Some(Expression::ComputedMemberExpression(member)) = raw {
            if let Expression::Identifier(root) =
                crate::syntax_helpers::unwrap_ts_wrappers(&member.object)
            {
                let name = root.name.as_str();
                if let Some(scope) = self.callee_binding_scope(name) {
                    self.value_flow
                        .identifiers
                        .record_returns
                        .insert(self.value_flow.returns.len(), (scope, name.to_owned()));
                    return;
                }
            }
        }
        if matches!(value, ValueExpression::Unknown)
            && !expression.is_some_and(origins::scalar_literal)
        {
            self.value_flow
                .identifiers
                .opaque_identifier_returns
                .insert(owner);
        }
    }
}
