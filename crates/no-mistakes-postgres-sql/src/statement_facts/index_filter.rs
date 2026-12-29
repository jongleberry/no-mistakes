//! Mandatory lookup operands retained while the statement AST is available.
use crate::idents::{ident_key, unwrap_expr};
use crate::statements::value::{is_placeholder_ident_at, PlaceholderPositions};
use sqlparser::ast::{BinaryOperator as Op, Expr, TableFactor, TableWithJoins};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IndexFilter {
    pub probes: Vec<Probe>,
    pub conditions: Vec<String>,
    pub columns: Vec<String>,
    pub indirect: bool,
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
        tables: &[TableWithJoins],
        positions: PlaceholderPositions<'_>,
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
        let mut filter = Self::default();
        filter.visit(expr?, positions, &qualifier);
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
        let Some(condition) = self.unqualified(expr, positions, qualifier) else {
            self.uncertain = true;
            return;
        };
        self.conditions.push(condition.to_string());
        let expr = &condition;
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
            Expr::AnyOp {
                left,
                compare_op: Op::Eq,
                right,
                ..
            } if array_bound(right, positions) => (left, false),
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
            Expr::Function(_) | Expr::Cast { .. } | Expr::BinaryOp { .. } => None,
            _ => {
                self.uncertain = true;
                return;
            }
        };
        let key = operand.to_string();
        self.probes.push(Probe { key, column, range });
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

fn array_bound(expr: &Expr, positions: PlaceholderPositions<'_>) -> bool {
    match unwrap_expr(expr) {
        Expr::Cast { expr, .. } => array_bound(expr, positions),
        Expr::Array(array) => array.elem.iter().all(|v| array_bound(v, positions)),
        Expr::Identifier(id) => is_placeholder_ident_at(id, positions),
        Expr::Value(_) => true,
        _ => false,
    }
}
