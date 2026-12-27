use super::{Calls, Origin};
use oxc_ast::ast::{Argument, Expression};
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
}

impl Flow {
    pub(super) fn combine(self, other: Self) -> Self {
        use Flow::{Next, None, Pair, Request, Response};
        match (self, other) {
            (Pair, _) | (_, Pair) | (Request, Response) | (Response, Request) => Pair,
            (Next, None) | (None, Next) => None,
            (None | Next, value) => value,
            (value, _) => value,
        }
    }

    pub(super) fn collect(values: &[Self]) -> Self {
        values.iter().copied().fold(Self::None, Self::combine)
    }
}

impl<'a> Calls<'a> {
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
            // A returned value can alias a call argument. Keep the possible
            // inputs even if the transform itself is unavailable.
            Expression::CallExpression(call) => {
                call.arguments.iter().fold(Flow::None, |flow, arg| {
                    let value = match arg {
                        Argument::SpreadElement(spread) => self.flow(&spread.argument),
                        _ => arg
                            .as_expression()
                            .map_or(Flow::None, |value| self.flow(value)),
                    };
                    flow.combine(value)
                })
            }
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
                inputs.flow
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
    pub(super) fn flow(&self) -> Flow {
        match self {
            Self::Value(flow) | Self::Fields(_, flow) => *flow,
            Self::Arguments(values) => Flow::collect(values),
            Self::Targets(targets) => targets.flow,
            Self::Unknown => Flow::None,
        }
    }
}
