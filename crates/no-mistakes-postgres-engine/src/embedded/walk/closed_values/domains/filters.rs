use super::{
    deferred::List, filtered, imported::ImportKind, unwrap_ts_wrappers, BindingPattern, Expression,
    Program,
};
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{BinaryOperator, LogicalOperator, UnaryOperator};

/// Keep the predicate tree, including grouping, without retaining AST nodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::embedded::walk) enum Predicate {
    Compare { key: String, equal: bool },
    And(Box<Self>, Box<Self>),
    Or(Box<Self>, Box<Self>),
    Not(Box<Self>),
}

impl Predicate {
    pub(super) fn matches(&self, value: &str) -> bool {
        match self {
            Self::Compare { key, equal } => (key == value) == *equal,
            Self::And(left, right) => left.matches(value) && right.matches(value),
            Self::Or(left, right) => left.matches(value) || right.matches(value),
            Self::Not(inner) => !inner.matches(value),
        }
    }

    fn capture(expr: &Expression<'_>, param: &str, depth: u8) -> Option<Self> {
        let remaining = depth.checked_sub(1)?;
        let child = |e: &Expression<'_>| Self::capture(e, param, remaining).map(Box::new);
        match unwrap_ts_wrappers(expr) {
            Expression::LogicalExpression(logical) => match logical.operator {
                LogicalOperator::And => {
                    Some(Self::And(child(&logical.left)?, child(&logical.right)?))
                }
                LogicalOperator::Or => {
                    Some(Self::Or(child(&logical.left)?, child(&logical.right)?))
                }
                _ => None,
            },
            Expression::UnaryExpression(u) if u.operator == UnaryOperator::LogicalNot => {
                Some(Self::Not(child(&u.argument)?))
            }
            Expression::BinaryExpression(b) => {
                let (Expression::Identifier(id), Expression::StringLiteral(key)) =
                    (unwrap_ts_wrappers(&b.left), unwrap_ts_wrappers(&b.right))
                else {
                    return None;
                };
                if id.name != param {
                    return None;
                }
                let equal = match b.operator {
                    BinaryOperator::StrictEquality => true,
                    BinaryOperator::StrictInequality => false,
                    _ => return None,
                };
                Some(Self::Compare {
                    key: key.value.as_str()?.to_owned(),
                    equal,
                })
            }
            _ => None,
        }
    }
}

// Save the comparison, never the callback or the parsed file.
fn chain(mut expr: &Expression<'_>) -> Option<List> {
    let name = filtered::root(expr)?.to_owned();
    let mut predicates = Vec::new();
    while let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        let Expression::ArrowFunctionExpression(arrow) = call.arguments.first()?.as_expression()?
        else {
            return None;
        };
        let param = arrow.params.items.first()?;
        let BindingPattern::BindingIdentifier(id) = &param.pattern else {
            return None;
        };
        if member.optional || call.optional || param.initializer.is_some() || arrow.r#async {
            return None;
        }
        predicates.push(Predicate::capture(
            arrow.get_expression()?,
            id.name.as_str(),
            64,
        )?);
        expr = &member.object;
    }
    Some(List {
        name,
        kind: ImportKind::Filter,
        find: None,
        guards: Vec::new(),
        predicates,
    })
}

pub(super) fn collect(
    program: &Program<'_>,
    unsafe_names: &FxHashSet<String>,
) -> FxHashMap<String, List> {
    filtered::consts(program)
        .filter_map(|item| {
            let BindingPattern::BindingIdentifier(id) = &item.id else {
                return None;
            };
            if unsafe_names.contains(id.name.as_str()) {
                return None;
            }
            Some((id.name.to_string(), chain(item.init.as_ref()?)?))
        })
        .collect()
}
