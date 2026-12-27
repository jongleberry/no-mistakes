use super::{Calls, Origin};
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_ast_visit::{walk, Visit};

/// What an argument carries, independently of which module a callee resolves to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Flow {
    #[default]
    None,
    Request,
    Response,
    Next,
    Pair,
    // A transform may preserve an argument without proving its identity.
    MaybeRequest,
    MaybeResponse,
}

impl Flow {
    pub(super) fn transformed(self) -> Self {
        match self {
            Self::Request => Self::MaybeRequest,
            Self::Response => Self::MaybeResponse,
            Self::Next => Self::None,
            other => other,
        }
    }

    pub(super) fn combine(self, other: Self) -> Self {
        use Flow::{MaybeRequest, MaybeResponse, Next, None, Pair, Request, Response};
        match (self, other) {
            (Pair, _)
            | (_, Pair)
            | (Request | MaybeRequest, Response | MaybeResponse)
            | (Response | MaybeResponse, Request | MaybeRequest) => Pair,
            (Next, None) | (None, Next) => None,
            (_, MaybeRequest | MaybeResponse) => other,
            (None | Next, value) => value,
            (value, _) => value,
        }
    }

    pub(super) fn collect(values: &[Self]) -> Self {
        values.iter().copied().fold(Self::None, Self::combine)
    }
}

impl<'a> Calls<'a> {
    // Inspect a method receiver once. Recomputing it separately for the
    // module and the possible inputs would double the work at each chained call.
    pub(super) fn call_result(&self, call: &'a CallExpression<'a>) -> Origin<'a> {
        let (callee, receiver) = match call.callee.get_inner_expression().as_member_expression() {
            Some(member) => {
                let owner = self.origin(member.object());
                let receiver = owner.container_flow();
                (owner.member(member), receiver)
            }
            None => (self.origin(&call.callee), Flow::None),
        };
        let flow = call
            .arguments
            .iter()
            .fold(receiver, |flow, arg| {
                let value = match arg {
                    Argument::SpreadElement(spread) => self.flow(&spread.argument),
                    _ => arg
                        .as_expression()
                        .map_or(Flow::None, |value| self.flow(value)),
                };
                flow.combine(value)
            })
            .transformed();
        if let Origin::Targets(mut targets) = callee.derived() {
            targets.flow = flow;
            Origin::Targets(targets)
        } else {
            Origin::Value(flow)
        }
    }

    pub(super) fn flow(&self, expression: &'a Expression<'a>) -> Flow {
        match expression.get_inner_expression() {
            Expression::Identifier(_) => self.origin(expression).flow(),
            Expression::ChainExpression(chain) if chain.expression.is_member_expression() => self
                .member_origin(chain.expression.to_member_expression())
                .flow(),
            Expression::ArrayExpression(_)
            | Expression::ObjectExpression(_)
            | Expression::ConditionalExpression(_)
            | Expression::LogicalExpression(_) => self.origin(expression).flow(),
            expr if expr.is_member_expression() => self.origin(expr).flow(),
            Expression::CallExpression(_) => self.origin(expression).flow(),
            // Closures and constructors are visited independently. Primitive
            // results do not pass their operands to the receiving handler.
            Expression::FunctionExpression(_)
            | Expression::ArrowFunctionExpression(_)
            | Expression::BinaryExpression(_)
            | Expression::UnaryExpression(_)
            | Expression::TemplateLiteral(_)
            | Expression::NewExpression(_) => Flow::None,
            other => {
                let mut inputs = Inputs {
                    calls: self,
                    flow: Flow::None,
                };
                walk::walk_expression(&mut inputs, other);
                inputs.flow.transformed()
            }
        }
    }
}

// An unmodelled expression cannot by itself prove plain middleware. Retain
// any request and response it might carry, without treating arbitrary
// identifiers or fields as HTTP objects.
struct Inputs<'c, 'a> {
    calls: &'c Calls<'a>,
    flow: Flow,
}

impl<'a> Visit<'a> for Inputs<'_, 'a> {
    fn visit_expression(&mut self, expr: &Expression<'a>) {
        self.flow = self.flow.combine(self.calls.flow(self.alloc(expr)));
    }
}

impl Origin<'_> {
    fn container_flow(&self) -> Flow {
        match self {
            Self::Arguments(_) | Self::Fields(..) => self.flow(),
            _ if self.flow() == Flow::Pair => Flow::Pair,
            _ => Flow::None,
        }
    }

    pub(super) fn flow(&self) -> Flow {
        match self {
            Self::Value(flow) | Self::Fields(_, flow) => *flow,
            Self::Arguments(values) => Flow::collect(values),
            Self::Targets(targets) => targets.flow,
            Self::Unknown => Flow::None,
        }
    }
}
