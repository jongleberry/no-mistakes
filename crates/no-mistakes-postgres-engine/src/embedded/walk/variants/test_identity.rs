//! Which tests in one function must agree. A plain `const`, or a parameter
//! that is never written, destructured or not, keeps its truth and its
//! `null`/`undefined` comparisons, so every such test of it shares one
//! decision. Other tests, such as of a `let`, a destructured `const`, a
//! property, or a call, and every test inside `with`, keep one decision per
//! test site.

use super::super::stable_binds::Writes;
use super::super::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryExpression, BinaryOperator, Expression, FormalParameters};

const DECLARATION: u64 = 1 << 32;
// Comparisons are separate from truth: `""` is falsy but not `undefined`.
const IS_UNDEFINED: u64 = 1 << 57;
const IS_NULL: u64 = 1 << 58;
const IS_NULLISH: u64 = 1 << 59;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn record_stable_tests(
        &mut self,
        params: &FormalParameters<'_>,
        writes: &Writes,
    ) {
        // `eval` and `arguments` can write a parameter without naming it.
        if writes.opaque {
            return;
        }
        let patterns = params.items.iter().map(|param| &param.pattern);
        let rest = params.rest.iter().map(|rest| &rest.rest.argument);
        for pattern in patterns.chain(rest) {
            super::super::resolve::for_each_bound_identifier(pattern, &mut |id| {
                if !writes.names.contains(id.name.as_str()) {
                    self.stable_tests.insert(id.span.start);
                }
            });
        }
        if let Some(outputs) = &mut self.outputs {
            for param in &params.items {
                let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &param.pattern else {
                    continue;
                };
                let start = id.span.start;
                if self.stable_tests.contains(&start) {
                    outputs.note_boolean_parameter(
                        param,
                        id,
                        DECLARATION | u64::from(start),
                        self.member_query_proof.scope_ids.last().copied(),
                    );
                }
            }
        }
    }

    /// The declaration behind `name` when it is a `const` or a stable parameter.
    fn stable_declaration(&self, name: &str) -> Option<(u32, bool)> {
        let binding = self.binding(name)?;
        let declaration = binding.value_identity?.get() - 1;
        let parameter = self.stable_tests.contains(&declaration);
        (parameter || binding.condition_key.is_some()).then_some((declaration, parameter))
    }

    /// The truth key of a parameter; `const` bindings carry their own.
    pub(in crate::embedded::walk) fn parameter_test_key(&self, name: &str) -> Option<u64> {
        let (declaration, parameter) = self.stable_declaration(name)?;
        parameter.then_some(DECLARATION | u64::from(declaration))
    }

    /// The key and arm of `binding === undefined` and its spellings.
    pub(super) fn comparison_test_key(&self, test: &BinaryExpression<'_>) -> Option<(u64, u32)> {
        let (strict, arm) = match test.operator {
            BinaryOperator::StrictEquality => (true, 0),
            BinaryOperator::StrictInequality => (true, 1),
            BinaryOperator::Equality => (false, 0),
            BinaryOperator::Inequality => (false, 1),
            _ => return None,
        };
        let sides = [(&test.left, &test.right), (&test.right, &test.left)];
        sides.into_iter().find_map(|(tested, against)| {
            let Expression::Identifier(binding) = unwrap_ts_wrappers(tested) else {
                return None;
            };
            let kind = match unwrap_ts_wrappers(against) {
                Expression::StringLiteral(literal) if strict => {
                    // Only a complete two-member domain makes equality to either
                    // literal the same binary decision, with opposite polarity.
                    let (declaration, _) = self.stable_declaration(binding.name.as_str())?;
                    let column = self.domain_column(tested)?;
                    if column.id != declaration
                        || column.count != 2
                        || column.values.len() != 2
                        || column.values[0] == column.values[1]
                    {
                        return None;
                    }
                    let position = column
                        .values
                        .iter()
                        .position(|v| Some(v.as_str()) == literal.value.as_str())?;
                    return Some(((1 << 56) | u64::from(declaration), arm ^ position as u32));
                }
                Expression::NullLiteral(_) => IS_NULL,
                Expression::Identifier(id)
                    if id.name == "undefined" && self.binding("undefined").is_none() =>
                {
                    IS_UNDEFINED
                }
                _ => return None,
            };
            let kind = if strict { kind } else { IS_NULLISH };
            let (declaration, _) = self.stable_declaration(binding.name.as_str())?;
            Some((kind | u64::from(declaration), arm))
        })
    }
}
