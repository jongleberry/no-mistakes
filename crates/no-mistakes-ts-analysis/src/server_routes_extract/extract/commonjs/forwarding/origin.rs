use super::super::server_module_from_require;
use super::Calls;
use oxc_ast::ast::Expression;
use std::collections::BTreeSet;

#[derive(Clone, Default)]
pub(super) enum Origin {
    Request,
    Response,
    LocalFunction,
    #[default]
    Unknown,
    Modules(BTreeSet<String>),
}

impl Origin {
    pub(super) fn module(source: String) -> Self {
        Self::Modules(BTreeSet::from([source]))
    }

    fn derived(self) -> Self {
        match self {
            Self::Modules(_) => self,
            _ => Self::Unknown,
        }
    }

    fn either(self, other: Self) -> Self {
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

impl Calls {
    pub(super) fn origin(&self, expr: &Expression<'_>) -> Origin {
        let expr = expr.get_inner_expression();
        match expr {
            Expression::Identifier(id) => std::iter::once(&self.bindings)
                .chain(self.scopes.iter().rev())
                .find_map(|scope| scope.get(id.name.as_str()))
                .cloned()
                .unwrap_or_default(),
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
                Origin::LocalFunction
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
