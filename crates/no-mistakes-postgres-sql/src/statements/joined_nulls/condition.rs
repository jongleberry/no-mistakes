use super::{labels, parts, Arm, Key, Op};
use sqlparser::ast::{Expr, InTarget};

impl Key<'_> {
    pub(super) fn conditions(
        mut self,
        on: &[&Expr],
        filters: &[&Expr],
        positions: &mut Vec<(usize, usize)>,
    ) -> Vec<Vec<Arm>> {
        let mut conditions: Vec<_> = on
            .iter()
            .filter_map(|term| self.condition(term, positions))
            .collect();
        // Extra ON filters can null-extend the joined alias while a WHERE
        // lookup through the source key still reads the rejected row.
        self.share_source = on.len() == 1;
        conditions.extend(
            filters
                .iter()
                .filter_map(|term| self.condition(term, positions)),
        );
        conditions
    }

    fn condition(&self, expr: &Expr, positions: &mut Vec<(usize, usize)>) -> Option<Vec<Arm>> {
        if !matches!(
            expr,
            Expr::Exists { negated: false, .. } | Expr::BinaryOp { op: Op::Or, .. }
        ) {
            return None;
        }
        let arms: Vec<_> = parts(expr, Op::Or)
            .into_iter()
            .map(|arm| self.arm(arm, positions))
            .collect();
        arms.iter().any(|arm| !arm.nulls.is_empty()).then_some(arms)
    }

    fn arm(&self, expr: &Expr, positions: &mut Vec<(usize, usize)>) -> Arm {
        let mut arm = Arm {
            other_lookup: false,
            nulls: Vec::new(),
            labels: Vec::new(),
        };
        for term in parts(expr, Op::And) {
            match term {
                Expr::Exists {
                    subquery,
                    negated: false,
                } => {
                    arm.other_lookup |= self.other_lookup(subquery);
                    arm.nulls.extend(self.nulls(subquery, positions));
                }
                Expr::BinaryOp {
                    left,
                    op: Op::Eq,
                    right,
                } => arm.labels.extend(labels(
                    left,
                    std::slice::from_ref(right.as_ref()),
                    self.outer,
                )),
                Expr::In {
                    expr,
                    target: InTarget::List(values),
                    negated: false,
                    ..
                } => arm.labels.extend(labels(expr, values, self.outer)),
                _ => {}
            }
        }
        arm
    }
}
