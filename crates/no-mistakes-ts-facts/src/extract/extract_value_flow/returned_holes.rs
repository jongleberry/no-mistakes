use super::{Expression, ImportCollector};
use crate::extract::CallableId;
use oxc_ast::ast::{IdentifierReference, TemplateLiteral};
use oxc_ast_visit::Visit;

impl ImportCollector {
    pub(super) fn note_compound_holes(
        &mut self,
        owner: CallableId,
        template: &TemplateLiteral<'_>,
    ) {
        let names: Vec<_> = self
            .value_flow
            .parameters
            .iter()
            .filter(|parameter| parameter.owner == owner)
            .map(|parameter| parameter.name.as_str())
            .collect();
        if names.is_empty() {
            return;
        }
        let index = self.value_flow.returns.len();
        for (hole, expression) in template.expressions.iter().enumerate() {
            if matches!(
                crate::syntax_helpers::unwrap_ts_wrappers(expression),
                Expression::Identifier(_)
            ) {
                continue;
            }
            // Value flow can discard tests and call receivers. Check the original
            // expression before treating any of its inputs as independent sources.
            let mut references = ParameterReferences {
                names: &names,
                found: false,
            };
            references.visit_expression(expression);
            if references.found {
                self.value_flow
                    .identifiers
                    .compound_parameter_holes
                    .insert((index, hole));
            }
        }
    }
}

struct ParameterReferences<'a> {
    names: &'a [&'a str],
    found: bool,
}

impl<'a> Visit<'a> for ParameterReferences<'_> {
    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        self.found |= self.names.contains(&identifier.name.as_str());
    }
}
