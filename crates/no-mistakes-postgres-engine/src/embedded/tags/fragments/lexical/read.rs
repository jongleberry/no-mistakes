use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ChainElement, Expression, IdentifierReference};
use std::borrow::Cow;

/// `root`, `root()`, or a property of either, such as `root.paging.filter`.
pub(in crate::embedded) struct Read<'e, 'a> {
    pub(in crate::embedded) root: &'e IdentifierReference<'a>,
    pub(in crate::embedded) called: bool,
    /// The property names, last one first.
    pub(in crate::embedded) path: Vec<Cow<'e, str>>,
}

impl<'e, 'a> Read<'e, 'a> {
    // Retain the receiver when a dynamic key prevents exact projection.
    pub(in crate::embedded::tags::fragments) fn base(mut expr: &'e Expression<'a>) -> Option<Self> {
        loop {
            expr = match unwrap_ts_wrappers(expr) {
                Expression::StaticMemberExpression(member) => &member.object,
                Expression::ComputedMemberExpression(member) => &member.object,
                other => return Self::of(other),
            };
        }
    }

    pub(in crate::embedded) fn of(expr: &'e Expression<'a>) -> Option<Self> {
        let mut path = Vec::new();
        let mut expr = unwrap_ts_wrappers(expr);
        loop {
            let (object, name) = match expr {
                Expression::Identifier(root) => {
                    return Some(Self {
                        root,
                        called: false,
                        path,
                    })
                }
                Expression::CallExpression(call) => {
                    let Expression::Identifier(root) = unwrap_ts_wrappers(&call.callee) else {
                        return None;
                    };
                    return Some(Self {
                        root,
                        called: true,
                        path,
                    });
                }
                Expression::StaticMemberExpression(member) => {
                    (&member.object, member.property.name.as_str().into())
                }
                Expression::ComputedMemberExpression(member) => {
                    (&member.object, property(&member.expression)?)
                }
                Expression::ChainExpression(chain) => match &chain.expression {
                    ChainElement::StaticMemberExpression(member) => {
                        (&member.object, member.property.name.as_str().into())
                    }
                    ChainElement::ComputedMemberExpression(member) => {
                        (&member.object, property(&member.expression)?)
                    }
                    _ => return None,
                },
                _ => return None,
            };
            path.push(name);
            expr = unwrap_ts_wrappers(object);
        }
    }
}

fn property<'a>(expression: &Expression<'a>) -> Option<Cow<'a, str>> {
    match unwrap_ts_wrappers(expression) {
        Expression::StringLiteral(key) => Some(js_literal(key)),
        Expression::NumericLiteral(key) => Some(Cow::Owned(key.value.to_string())),
        _ => None,
    }
}
