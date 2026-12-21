use super::super::{unwrap_ts_wrappers, Arc, Domain, Rows, ScopeVisitor};
use oxc_ast::ast::{BinaryOperator, BindingIdentifier, ConditionalExpression, Expression};

pub(crate) fn selector<'a>(c: &'a ConditionalExpression<'_>) -> Option<&'a str> {
    let Expression::BinaryExpression(test) = unwrap_ts_wrappers(&c.test) else {
        return None;
    };
    let Expression::Identifier(id) = unwrap_ts_wrappers(&test.left) else {
        return None;
    };
    (test.operator == BinaryOperator::StrictEquality
        && matches!(
            unwrap_ts_wrappers(&test.right),
            Expression::StringLiteral(_)
        ))
    .then_some(id.name.as_str())
}

fn index<'a>(expr: &'a Expression<'_>) -> Option<(&'a str, u32, usize)> {
    let Expression::ComputedMemberExpression(m) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let Expression::Identifier(xs) = unwrap_ts_wrappers(&m.object) else {
        return None;
    };
    let Expression::NumericLiteral(n) = unwrap_ts_wrappers(&m.expression) else {
        return None;
    };
    (!m.optional && n.value.fract() == 0.0).then_some((
        xs.name.as_str(),
        xs.span.start,
        n.value as usize,
    ))
}

pub(crate) fn elements<'a>(
    c: &'a ConditionalExpression<'_>,
) -> Option<(&'a str, [u32; 2], [usize; 2])> {
    selector(c)?;
    let (xs, then_start, then_index) = index(&c.consequent)?;
    let (ys, else_start, else_index) = index(&c.alternate)?;
    (xs == ys).then_some((xs, [then_start, else_start], [then_index, else_index]))
}

impl ScopeVisitor<'_> {
    pub(super) fn alternatives<T>(
        &self,
        c: &ConditionalExpression<'_>,
        values: [T; 2],
    ) -> Option<Vec<T>> {
        let Expression::BinaryExpression(test) = unwrap_ts_wrappers(&c.test) else {
            return None;
        };
        let Expression::StringLiteral(lit) = unwrap_ts_wrappers(&test.right) else {
            return None;
        };
        let column = self.domain_column(&test.left)?;
        if column.count != column.values.len() {
            return None;
        }
        let key = lit.value.as_str()?;
        Some(
            values
                .into_iter()
                .enumerate()
                .filter_map(|(i, value)| {
                    column
                        .values
                        .iter()
                        .any(|s| (s == key) == (i == 0))
                        .then_some(value)
                })
                .collect(),
        )
    }

    pub(super) fn bind_choice(
        &mut self,
        id: &BindingIdentifier<'_>,
        c: &ConditionalExpression<'_>,
    ) -> Option<()> {
        let (xs, _, indices) = elements(c)?;
        let rows = self.array_rows(xs)?;
        let items = self
            .alternatives(c, indices)?
            .into_iter()
            .map(|i| rows.items.get(i).cloned())
            .collect::<Option<Vec<_>>>()?;
        self.domain_bind(
            id.name.as_str(),
            Domain {
                id: id.span.start,
                rows: Arc::new(Rows {
                    count: items.len(),
                    items,
                }),
                field: None,
                typed: false,
                after: 0,
            },
        );
        Some(())
    }
}
