use super::{BindingPattern, Expression, ImportCollector};
use crate::extract::CallableId;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    FormalParameters, IdentifierReference, TemplateLiteral, VariableDeclarationKind,
};
use oxc_ast_visit::Visit;

impl ImportCollector {
    pub(in crate::extract) fn note_template_parameters(
        &mut self,
        owner: CallableId,
        params: &FormalParameters<'_>,
        first: usize,
    ) {
        let scope = self.current_lexical_scope_id();
        // Rest and unsupported patterns have no positional argument to substitute.
        for pattern in params
            .items
            .iter()
            .map(|p| &p.pattern)
            .filter(|pattern| !matches!(pattern, BindingPattern::BindingIdentifier(_)))
            .chain(params.rest.iter().map(|p| &p.rest.argument))
        {
            for id in pattern.get_binding_identifiers() {
                self.template_inputs
                    .entry((owner, scope))
                    .or_default()
                    .insert(id.name.to_string(), None);
            }
        }
        for (index, param) in self.value_flow.parameters[first..].iter().enumerate() {
            if param.owner == owner {
                self.template_inputs
                    .entry((owner, param.scope))
                    .or_default()
                    .insert(param.name.clone(), Some(first + index));
            }
        }
    }

    pub(in crate::extract) fn note_template_local(
        &mut self,
        kind: VariableDeclarationKind,
        pattern: &BindingPattern<'_>,
        init: &Expression<'_>,
    ) {
        let Some(owner) = self.current_function_id() else {
            return;
        };
        let mut reads = ParameterReferences {
            collector: self,
            owner,
            found: false,
        };
        reads.visit_expression(init);
        reads.visit_binding_pattern(pattern);
        if !reads.found {
            return;
        }
        let alias = if kind == VariableDeclarationKind::Const
            && matches!(pattern, BindingPattern::BindingIdentifier(_))
        {
            self.direct_input(owner, init)
        } else {
            None
        };
        for id in pattern.get_binding_identifiers() {
            let name = id.name.as_str();
            let scope = self
                .callee_binding_scope(name)
                .unwrap_or(self.current_lexical_scope_id());
            self.template_inputs
                .entry((owner, scope))
                .or_default()
                .insert(name.to_owned(), alias);
        }
    }

    fn template_input(&self, owner: CallableId, name: &str) -> Option<&Option<usize>> {
        let scope = self.callee_binding_scope(name)?;
        self.template_inputs.get(&(owner, scope))?.get(name)
    }

    fn direct_input(&self, owner: CallableId, expression: &Expression<'_>) -> Option<usize> {
        let Expression::Identifier(id) = unwrap_ts_wrappers(expression) else {
            return None;
        };
        *self.template_input(owner, id.name.as_str())?
    }

    pub(super) fn note_parameter_holes(
        &mut self,
        owner: CallableId,
        template: &TemplateLiteral<'_>,
        origin: Option<super::origins::TextOrigin>,
    ) {
        let index = self.value_flow.returns.len();
        let parts = template
            .quasis
            .iter()
            .map(|part| crate::ast::template_quasi_text(part).into_owned())
            .collect();
        self.value_flow
            .identifiers
            .template_returns
            .insert(index, parts);
        if let Some(origin) = origin {
            self.value_flow
                .identifiers
                .template_origins
                .insert(index, origin);
        }
        for (hole, expression) in template.expressions.iter().enumerate() {
            // Value flow can discard tests and call receivers. Check original syntax.
            let mut reads = ParameterReferences {
                collector: self,
                owner,
                found: false,
            };
            reads.visit_expression(expression);
            if reads.found {
                let input = self.direct_input(owner, expression);
                self.value_flow
                    .identifiers
                    .parameter_holes
                    .insert((index, hole), input);
            }
        }
    }
}

struct ParameterReferences<'a> {
    collector: &'a ImportCollector,
    owner: CallableId,
    found: bool,
}

impl<'a> Visit<'a> for ParameterReferences<'_> {
    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        self.found |= self
            .collector
            .template_input(self.owner, identifier.name.as_str())
            .is_some();
    }
}
