use super::super::server_module_from_require;
use super::{Calls, Flow, Helper};
use oxc_ast::ast::Expression;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default)]
pub(super) enum Origin<'a> {
    Value(Flow),
    Arguments(Vec<Flow>),
    #[default]
    Unknown,
    Targets(Targets<'a>),
}

// A write may be conditional. Keep each possible body once even when
// aliases repeatedly merge the same alternatives.
#[derive(Clone, Default)]
pub(super) struct Targets<'a> {
    pub(super) helpers: BTreeMap<u32, Helper<'a>>,
    pub(super) modules: BTreeSet<String>,
    pub(super) unknown: bool,
    pub(super) flow: Flow,
}

impl<'a> Origin<'a> {
    pub(super) fn local(helper: Helper<'a>) -> Self {
        let mut targets = Targets::default();
        targets.helpers.insert(helper.location().0, helper);
        Self::Targets(targets)
    }

    pub(super) fn module(source: String) -> Self {
        let mut targets = Targets::default();
        targets.modules.insert(source);
        Self::Targets(targets)
    }

    fn derived(self) -> Self {
        match self {
            Self::Targets(mut targets) if !targets.modules.is_empty() => {
                targets.helpers.clear();
                Self::Targets(targets)
            }
            _ => Self::Unknown,
        }
    }

    fn targets(self) -> Targets<'a> {
        match self {
            Self::Targets(targets) => targets,
            value => Targets {
                flow: value.flow(),
                unknown: true,
                ..Targets::default()
            },
        }
    }

    pub(super) fn either(self, other: Self) -> Self {
        let mut targets = self.targets();
        let other = other.targets();
        targets.modules.extend(other.modules);
        targets.helpers.extend(other.helpers);
        targets.unknown |= other.unknown;
        targets.flow = targets.flow.combine(other.flow);
        Self::Targets(targets)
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
            Expression::ArrayExpression(_) | Expression::ObjectExpression(_) => {
                Origin::Value(self.flow(expr))
            }
            Expression::ArrowFunctionExpression(arrow) => {
                Origin::local(Helper::Arrow(arrow, self.current))
            }
            Expression::FunctionExpression(func) => {
                Origin::local(Helper::Function(func, self.current))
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
