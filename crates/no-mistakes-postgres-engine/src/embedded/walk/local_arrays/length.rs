//! `if (filters.length === 0) return` tells which versions of a list go on.
use super::super::variants::{Recovered, ValueKind};
use super::super::ScopeVisitor;
use super::handle_syntax::{member_of, parent};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, Expression, StaticMemberExpression, UnaryOperator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::{GetSpan, Span};

/// `list.length` where `node` is `list`, in a place that only reads it.
pub(super) fn read(semantic: &Semantic<'_>, node: NodeId) -> Option<Span> {
    let (member, name) = member_of(semantic, node)?;
    if name.as_deref() != Some("length") {
        return None;
    }
    let (above, operand) = parent(semantic, member);
    let reads = match semantic.nodes().kind(above) {
        AstKind::UnaryExpression(unary) => unary.operator != UnaryOperator::Delete,
        AstKind::IfStatement(_)
        | AstKind::BinaryExpression(_)
        | AstKind::ConditionalExpression(_)
        | AstKind::LogicalExpression(_)
        | AstKind::TemplateLiteral(_) => true,
        _ => false,
    };
    reads.then_some(operand)
}

impl ScopeVisitor<'_> {
    /// The list a test asks about, and whether a true test means it has items.
    fn length_test<'e>(&self, test: &'e Expression<'_>) -> Option<(&'e str, bool)> {
        match unwrap_ts_wrappers(test) {
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
                let (list, filled) = self.length_test(&unary.argument)?;
                Some((list, !filled))
            }
            Expression::StaticMemberExpression(member) => Some((self.list_of(member)?, true)),
            Expression::BinaryExpression(binary) => {
                let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&binary.left)
                else {
                    return None;
                };
                let Expression::NumericLiteral(limit) = unwrap_ts_wrappers(&binary.right) else {
                    return None;
                };
                let filled = has_items(binary.operator, limit.value)?;
                Some((self.list_of(member)?, filled))
            }
            _ => None,
        }
    }

    fn list_of<'e>(&self, member: &'e StaticMemberExpression<'_>) -> Option<&'e str> {
        let Expression::Identifier(list) = unwrap_ts_wrappers(&member.object) else {
            return None;
        };
        self.arrays
            .lengths
            .contains(&member.span())
            .then_some(list.name.as_str())
    }

    /// The outcome of a length test for each version of the list. `None` for
    /// any other test, or when a version of the list may be missing.
    pub(in crate::embedded::walk) fn list_length_test(
        &self,
        test: &Expression<'_>,
        line: u32,
    ) -> Option<Vec<Recovered>> {
        let (list, filled) = self.length_test(test)?;
        let versions = self.lookup(list)?.variants?;
        if versions.iter().any(|version| version.variants_truncated) {
            return None;
        }
        let outcome = |version: Recovered| {
            let mut outcome = Recovered::empty(line);
            outcome.value = ValueKind::Boolean(version.sql.is_empty() != filled);
            outcome.choices = version.choices;
            outcome
        };
        Some(versions.into_iter().map(outcome).collect())
    }
}

/// Whether `length <operator> limit` holds for a list with items and not for
/// an empty one (`true`), or the other way round.
fn has_items(operator: BinaryOperator, limit: f64) -> Option<bool> {
    use BinaryOperator::{
        Equality, GreaterEqualThan, GreaterThan, Inequality, LessEqualThan, LessThan,
        StrictEquality, StrictInequality,
    };
    let zero = limit == 0.0;
    let one = (limit - 1.0).abs() < f64::EPSILON;
    match operator {
        GreaterThan | Inequality | StrictInequality if zero => Some(true),
        GreaterEqualThan if one => Some(true),
        LessEqualThan | Equality | StrictEquality if zero => Some(false),
        LessThan if one => Some(false),
        _ => None,
    }
}
