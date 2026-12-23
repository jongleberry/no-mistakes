//! The predicate tree of a `.filter` callback, kept without AST nodes. It
//! reads the item, its fields, string literals and variables by name.
use super::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, Expression, LogicalOperator, UnaryOperator};

/// What an item closure answers for `""` when the item is an object: truthy,
/// and equal to no source string.
pub(in super::super) const OBJECT: &str = "\u{1}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::embedded::walk) enum Predicate {
    /// The item against a literal.
    Compare {
        key: String,
        equal: bool,
    },
    /// The item against a variable.
    Same {
        variable: String,
        equal: bool,
    },
    /// The truthiness of the item (`""`) or of one of its fields.
    Truthy(String),
    /// The truthiness of a variable.
    Set(String),
    And(Box<Self>, Box<Self>),
    Or(Box<Self>, Box<Self>),
    Not(Box<Self>),
}

/// The value of an item (`""`) or one of its fields; `None` is `undefined`.
type Item<'a> = dyn Fn(&str) -> Option<&'a str> + 'a;
/// The value of a variable; `None` is `undefined`.
type Variables<'a> = dyn Fn(&str) -> Option<&'a str> + 'a;

impl Predicate {
    /// Whether the item passes a predicate that reads no variable.
    pub(in super::super) fn keeps(&self, item: &Item<'_>) -> bool {
        self.matches(item, &|_| None)
    }

    pub(in super::super) fn matches(&self, item: &Item<'_>, variables: &Variables<'_>) -> bool {
        let truthy = |value: Option<&str>| value.is_some_and(|text| !text.is_empty());
        match self {
            Self::Compare { key, equal } => (item("") == Some(key.as_str())) == *equal,
            Self::Same { variable, equal } => (item("") == variables(variable)) == *equal,
            Self::Truthy(field) => truthy(item(field)),
            Self::Set(variable) => truthy(variables(variable)),
            Self::And(l, r) => l.matches(item, variables) && r.matches(item, variables),
            Self::Or(l, r) => l.matches(item, variables) || r.matches(item, variables),
            Self::Not(inner) => !inner.matches(item, variables),
        }
    }

    /// Whether a field of the item is read; a string item has none that is
    /// known here.
    pub(in super::super) fn reads_field(&self) -> bool {
        match self {
            Self::Truthy(field) => !field.is_empty(),
            Self::And(l, r) | Self::Or(l, r) => l.reads_field() || r.reads_field(),
            Self::Not(inner) => inner.reads_field(),
            Self::Compare { .. } | Self::Same { .. } | Self::Set(_) => false,
        }
    }

    pub(in super::super) fn variables(&self) -> Vec<&str> {
        match self {
            Self::Same { variable, .. } | Self::Set(variable) => vec![variable],
            Self::And(l, r) | Self::Or(l, r) => [l.variables(), r.variables()].concat(),
            Self::Not(inner) => inner.variables(),
            Self::Compare { .. } | Self::Truthy(_) => Vec::new(),
        }
    }

    pub(in super::super) fn capture(expr: &Expression<'_>, param: &str, depth: u8) -> Option<Self> {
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
            Expression::Identifier(id) if id.name == param => Some(Self::Truthy(String::new())),
            Expression::Identifier(id) => Some(Self::Set(id.name.to_string())),
            Expression::StaticMemberExpression(m) if !m.optional => matches!(
                unwrap_ts_wrappers(&m.object),
                Expression::Identifier(id) if id.name == param
            )
            .then(|| Self::Truthy(m.property.name.to_string())),
            Expression::BinaryExpression(b) => {
                let equal = match b.operator {
                    BinaryOperator::StrictEquality => true,
                    BinaryOperator::StrictInequality => false,
                    _ => return None,
                };
                let item = |e: &Expression<'_>| matches!(unwrap_ts_wrappers(e), Expression::Identifier(id) if id.name == param);
                let other = if item(&b.left) {
                    &b.right
                } else if item(&b.right) {
                    &b.left
                } else {
                    return None;
                };
                match unwrap_ts_wrappers(other) {
                    Expression::StringLiteral(key) => Some(Self::Compare {
                        key: key.value.as_str()?.to_owned(),
                        equal,
                    }),
                    Expression::Identifier(id) if id.name != param => Some(Self::Same {
                        variable: id.name.to_string(),
                        equal,
                    }),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}
