use super::super::{anchors::reads_local_column, scope::outer_column};
use super::{BaseRel, Clause, PlaceholderPositions};
use crate::fx::FxHashSet;
use crate::statements::value::is_placeholder_ident_at;
use sqlparser::ast::{BinaryOperator, Expr, Spanned};

// Both passes borrow the same predicate. Record exact AST nodes before the
// column walk clones each transformation for the request's shared facts.
#[derive(Default)]
pub(super) struct Bounds {
    operands: FxHashSet<usize>,
    outer: FxHashSet<usize>,
}

fn identity(expr: &Expr) -> usize {
    std::ptr::from_ref(expr) as usize
}

impl Bounds {
    pub(super) fn collect(
        expression: &Expr,
        clause: Clause,
        local: &[BaseRel],
        outer: &[BaseRel],
        positions: PlaceholderPositions<'_>,
    ) -> Self {
        let mut bounds = Self::default();
        if clause == Clause::Having {
            return bounds;
        }
        positive_predicates(expression, &mut |expression| {
            let Expr::BinaryOp { left, op, right } = expression else {
                return;
            };
            if !matches!(
                op,
                BinaryOperator::Eq
                    | BinaryOperator::Lt
                    | BinaryOperator::LtEq
                    | BinaryOperator::Gt
                    | BinaryOperator::GtEq
            ) {
                return;
            }
            // Bare comparisons need neither index evidence nor catalog validation here.
            if ![left, right]
                .iter()
                .any(|side| matches!(unnest(side), Expr::Cast { .. } | Expr::Function(_)))
            {
                return;
            }
            let correlated = clause == Clause::Where && *op == BinaryOperator::Eq;
            for (operand, value) in [(left, right), (right, left)] {
                // Only this operand can establish a lookup. A sibling conjunct may
                // correlate the query while this equality filters the outer row.
                let reads_inner =
                    std::cell::LazyCell::new(|| reads_local_column(operand, local, positions));
                if bound(value, positions, &mut |expr| {
                    if correlated && outer_column(expr, local, outer, positions) && *reads_inner {
                        bounds.outer.insert(identity(expr));
                        true
                    } else {
                        false
                    }
                }) {
                    bounds.operands.insert(identity(unnest(operand)));
                }
            }
        });
        bounds
    }

    pub(super) fn is_outer(&self, expr: &Expr) -> bool {
        self.outer.contains(&identity(expr))
    }

    pub(super) fn is_operand(&self, expr: &Expr) -> bool {
        self.operands.contains(&identity(expr)) && expr.span().start.line > 0
    }
}

fn bound(
    expression: &Expr,
    positions: PlaceholderPositions<'_>,
    outer: &mut impl FnMut(&Expr) -> bool,
) -> bool {
    match unnest(expression) {
        Expr::Value(value) => !matches!(value.value, sqlparser::ast::Value::Null),
        Expr::Identifier(ident) => positions.is_some() && is_placeholder_ident_at(ident, positions),
        column @ Expr::CompoundIdentifier(_) => outer(column),
        Expr::Tuple(values) => all_fields(values, |value| bound(value, positions, outer)),
        Expr::Cast { expr, .. } => bound(expr, positions, outer),
        Expr::Function(function) => row_bound(function, positions, outer),
        _ => false,
    }
}
fn unnest(mut expression: &Expr) -> &Expr {
    while let Expr::Nested(inner) = expression {
        expression = inner;
    }
    expression
}

// Visit every field for ownership, even after a local field defeats the index proof.
fn all_fields<T>(fields: &[T], mut fixed: impl FnMut(&T) -> bool) -> bool {
    let mut independent = true;
    for field in fields {
        independent &= fixed(field);
    }
    independent
}

fn row_bound(
    function: &sqlparser::ast::Function,
    positions: PlaceholderPositions<'_>,
    outer: &mut impl FnMut(&Expr) -> bool,
) -> bool {
    use sqlparser::ast::{FunctionArg, FunctionArgExpr, FunctionArguments, ObjectNamePart};
    matches!(function.name.0.as_slice(), [ObjectNamePart::Identifier(name)] if name.quote_style.is_none() && name.value.eq_ignore_ascii_case("row"))
        && matches!(function.parameters, FunctionArguments::None)
        && function.filter.is_none()
        && function.over.is_none()
        && function.within_group.is_empty()
        && matches!(&function.args, FunctionArguments::List(list) if !list.args.is_empty()
            && list.clauses.is_empty()
            && list.duplicate_treatment.is_none()
            && all_fields(&list.args, |arg| matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(value)) if bound(value, positions, outer))))
}

fn positive_predicates(expression: &Expr, visit: &mut impl FnMut(&Expr)) {
    let expression = unnest(expression);
    if let Expr::BinaryOp {
        left,
        op: BinaryOperator::And | BinaryOperator::Or,
        right,
    } = expression
    {
        positive_predicates(left, visit);
        positive_predicates(right, visit);
    } else {
        visit(expression);
    }
}
