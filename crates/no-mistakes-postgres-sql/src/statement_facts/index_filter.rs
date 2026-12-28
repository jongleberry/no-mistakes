//! Mandatory lookup operands retained while the statement AST is available.
use crate::idents::{ident_key, unwrap_expr};
use crate::statements::value::{is_placeholder_ident_at, PlaceholderPositions};
use sqlparser::ast::{BinaryOperator as Op, Expr};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IndexFilter {
    pub probes: Vec<Probe>,
    pub conditions: Vec<String>,
    pub columns: Vec<String>,
    pub uncertain: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub key: String,
    pub column: Option<String>,
    pub range: bool,
}

impl IndexFilter {
    pub(crate) fn collect(
        expr: Option<&Expr>,
        joined: bool,
        positions: PlaceholderPositions<'_>,
    ) -> Option<Self> {
        let mut filter = Self {
            uncertain: joined,
            ..Self::default()
        };
        if !joined {
            filter.visit(expr?, positions);
        }
        Some(filter)
    }

    fn visit(&mut self, expr: &Expr, positions: PlaceholderPositions<'_>) {
        let expr = unwrap_expr(expr);
        if let Expr::BinaryOp {
            left,
            op: Op::And,
            right,
        } = expr
        {
            self.visit(left, positions);
            self.visit(right, positions);
            return;
        }
        let condition = self.unqualified(expr, positions);
        self.conditions.push(condition);
        let bound = |e: &Expr| match unwrap_expr(e) {
            Expr::Value(_) | Expr::TypedString(_) => true,
            Expr::Identifier(id) => is_placeholder_ident_at(id, positions),
            Expr::Cast { expr, .. } => {
                matches!(unwrap_expr(expr), Expr::Value(_))
                    || matches!(unwrap_expr(expr),Expr::Identifier(id) if is_placeholder_ident_at(id,positions))
            }
            _ => false,
        };
        let (operand, range) = match expr {
            Expr::BinaryOp {
                left,
                op: op @ (Op::Eq | Op::Lt | Op::LtEq | Op::Gt | Op::GtEq),
                right,
            } => match (bound(left), bound(right)) {
                (true, false) => (right, *op != Op::Eq),
                (false, true) => (left, *op != Op::Eq),
                (true, true) => return,
                _ => {
                    self.uncertain = true;
                    return;
                }
            },
            Expr::In {
                expr,
                target: sqlparser::ast::InTarget::List(list),
                negated: false,
                ..
            } if list.iter().all(bound) => (expr, false),
            Expr::Between {
                expr,
                low,
                high,
                negated: false,
            } if bound(low) && bound(high) => (expr, true),
            Expr::IsNull(_) | Expr::IsNotNull(_) | Expr::IsTrue(_) | Expr::IsFalse(_) => return,
            Expr::Identifier(id) if !is_placeholder_ident_at(id, positions) => return,
            _ => {
                self.uncertain = true;
                return;
            }
        };
        let operand = unwrap_expr(operand);
        let column = match operand {
            Expr::Identifier(id) => Some(ident_key(id)),
            Expr::CompoundIdentifier(ids) => ids.last().map(ident_key),
            Expr::Function(_) | Expr::Cast { .. } | Expr::BinaryOp { .. } => None,
            _ => {
                self.uncertain = true;
                return;
            }
        };
        let key = match &column {
            Some(_) => operand.to_string(),
            None => self.unqualified(operand, positions),
        };
        self.probes.push(Probe { key, column, range });
    }

    // The relation is known before evaluation. Strip its alias for comparing
    // expressions with DDL, where PostgreSQL only permits local columns.
    fn unqualified(&mut self, expr: &Expr, positions: PlaceholderPositions<'_>) -> String {
        let mut expr = expr.clone();
        let _ = crate::erased_visit_fn::visit_expressions_mut(&mut expr, |node| {
            if let Expr::CompoundIdentifier(parts) = node {
                if let Some(id) = parts.last() {
                    *node = Expr::Identifier(id.clone());
                }
            }
            if let Expr::Identifier(id) = node {
                if !is_placeholder_ident_at(id, positions) {
                    self.columns.push(ident_key(id));
                }
            }
            std::ops::ControlFlow::<()>::Continue(())
        });
        expr.to_string()
    }
}
