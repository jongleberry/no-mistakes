use super::super::server_module_from_require;
use super::{Calls, Helper};
use oxc_ast::ast::Expression;
use std::collections::BTreeSet;

#[derive(Clone, Default)]
pub(super) enum Origin<'a> {
    Request,
    Response,
    Rest,
    Local(Helper<'a>),
    #[default]
    Unknown,
    Modules(BTreeSet<String>),
}

impl Origin<'_> {
    pub(super) fn module(source: String) -> Self {
        Self::Modules(BTreeSet::from([source]))
    }

    fn derived(self) -> Self {
        match self {
            Self::Modules(_) => self,
            _ => Self::Unknown,
        }
    }

    pub(super) fn either(self, other: Self) -> Self {
        match (self, other) {
            (Self::Modules(mut a), Self::Modules(b)) => {
                a.extend(b);
                Self::Modules(a)
            }
            (modules @ Self::Modules(_), _) | (_, modules @ Self::Modules(_)) => modules,
            _ => Self::Unknown,
        }
    }
}

impl<'a> Calls<'a> {
    pub(super) fn origin(&self, expr: &'a Expression<'a>) -> Origin<'a> {
        let expr = expr.get_inner_expression();
        match expr {
            Expression::Identifier(id) => {
                std::iter::successors(Some(self.current), |index| self.scopes[*index].parent)
                    .find_map(|index| self.scopes[index].bindings.get(id.name.as_str()))
                    .cloned()
                    .unwrap_or_default()
            }
            Expression::ArrowFunctionExpression(arrow) => {
                Origin::Local(Helper::Arrow(arrow, self.current))
            }
            Expression::FunctionExpression(func) => {
                Origin::Local(Helper::Function(func, self.current))
            }
            Expression::CallExpression(call) => server_module_from_require(expr)
                .map(|source| Origin::module(source.into_owned()))
                .unwrap_or_else(|| self.origin(&call.callee).derived()),
            Expression::ConditionalExpression(choice) => self
                .origin(&choice.consequent)
                .either(self.origin(&choice.alternate)),
            Expression::LogicalExpression(choice) => {
                self.origin(&choice.left).either(self.origin(&choice.right))
            }
            _ => expr
                .as_member_expression()
                .map(|member| self.origin(member.object()).derived())
                .unwrap_or_default(),
        }
    }
}
