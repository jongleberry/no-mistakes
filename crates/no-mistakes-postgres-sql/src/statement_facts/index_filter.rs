//! Mandatory lookup operands retained while the statement AST is available.
use crate::idents::{ident_key, unwrap_expr};
use crate::statements::value::{is_placeholder_ident_at, PlaceholderPositions};
use sqlparser::ast::{BinaryOperator as Op, Expr, TableFactor, TableWithJoins};
mod operand;
pub use operand::Kind;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IndexFilter {
    pub probes: Vec<Probe>,
    pub conditions: Vec<Expr>,
    pub columns: Vec<String>,
    pub indirect: bool,
    pub outer_filter: bool,
    pub uncertain: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub key: Box<Expr>,
    pub column: Option<String>,
    pub kind: Kind,
}

impl IndexFilter {
    pub(crate) fn collect(
        expr: Option<&Expr>,
        tables: &[TableWithJoins],
        positions: PlaceholderPositions<'_>,
        having: &[&Expr],
        uncertain: bool,
    ) -> Option<Self> {
        let [table] = tables else {
            return Some(Self::indirect());
        };
        let TableFactor::Table { name, alias, .. } = &table.relation else {
            return Some(Self::indirect());
        };
        if !table.joins.is_empty() {
            return Some(Self::indirect());
        }
        let qualifier = alias.as_ref().map_or_else(
            || {
                name.0
                    .iter()
                    .filter_map(|part| part.as_ident().map(ident_key))
                    .collect::<Vec<_>>()
            },
            |a| vec![ident_key(&a.name)],
        );
        if expr.is_none() && having.is_empty() && !uncertain {
            return None;
        }
        let mut filter = Self {
            uncertain,
            ..Self::default()
        };
        for condition in expr.into_iter().chain(having.iter().copied()) {
            filter.visit(condition, positions, &qualifier);
        }
        Some(filter)
    }

    pub(crate) fn indirect() -> Self {
        Self {
            indirect: true,
            ..Self::default()
        }
    }

    fn visit(&mut self, expr: &Expr, positions: PlaceholderPositions<'_>, qualifier: &[String]) {
        let expr = unwrap_expr(expr);
        if let Expr::BinaryOp {
            left,
            op: Op::And,
            right,
        } = expr
        {
            self.visit(left, positions, qualifier);
            self.visit(right, positions, qualifier);
            return;
        }
        let previous = self.columns.len();
        let Some(condition) = self.unqualified(expr, positions, qualifier) else {
            self.uncertain = true;
            return;
        };
        self.conditions.push(condition);
        let expr = &self.conditions[self.conditions.len() - 1];
        let Some((operand, kind)) = operand::classify(expr, positions) else {
            if !operand::constant(expr) {
                self.uncertain = true;
            }
            return;
        };
        // A volatile call compared to a stable bound is not a lookup key.
        if self.columns.len() == previous {
            self.uncertain = true;
            return;
        }
        let operand = unwrap_expr(operand);
        let column = match operand {
            Expr::Identifier(id) => Some(ident_key(id)),
            Expr::Function(_) | Expr::Cast { .. } | Expr::BinaryOp { .. } => None,
            _ => {
                self.uncertain = true;
                return;
            }
        };
        let key = Box::new(operand.clone());
        self.probes.push(Probe { key, column, kind });
    }

    // The relation is known before evaluation. Strip its alias for comparing
    // expressions with DDL, where PostgreSQL only permits local columns.
    fn unqualified(
        &mut self,
        expr: &Expr,
        positions: PlaceholderPositions<'_>,
        qualifier: &[String],
    ) -> Option<Expr> {
        let mut expr = expr.clone();
        let result = crate::erased_visit_fn::visit_expressions_mut(&mut expr, |node| {
            if let Expr::CompoundIdentifier(parts) = node {
                let Some((id, prefix)) = parts.split_last() else {
                    return std::ops::ControlFlow::Break(());
                };
                let owner: Vec<_> = prefix.iter().map(ident_key).collect();
                if owner != qualifier && !(prefix.len() == 1 && qualifier.last() == owner.last()) {
                    return std::ops::ControlFlow::Break(());
                }
                *node = Expr::Identifier(id.clone());
            }
            if let Expr::Identifier(id) = node {
                if !is_placeholder_ident_at(id, positions) {
                    self.columns.push(ident_key(id));
                }
            }
            std::ops::ControlFlow::<()>::Continue(())
        });
        result.is_continue().then_some(expr)
    }
}
