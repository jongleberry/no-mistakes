use super::{Calls, Origin};
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectPropertyKind};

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
            (None | Next, value) => value,
            (value, _) => value,
        }
    }

    pub(super) fn collect(values: &[Self]) -> Self {
        values.iter().copied().fold(Self::None, Self::combine)
    }
}

impl<'a> Calls<'a> {
    // Reading a field does not pass its owner. Only the values placed inside
    // a container count, never its keys or the names of its properties.
    pub(super) fn flow(&self, expression: &'a Expression<'a>) -> Flow {
        match expression.get_inner_expression() {
            Expression::Identifier(_) => self.origin(expression).flow(),
            Expression::ArrayExpression(array) => {
                array.elements.iter().fold(Flow::None, |flow, element| {
                    let item = match element {
                        ArrayExpressionElement::SpreadElement(spread) => {
                            self.flow(&spread.argument)
                        }
                        _ => element
                            .as_expression()
                            .map_or(Flow::None, |value| self.flow(value)),
                    };
                    flow.combine(item)
                })
            }
            Expression::ObjectExpression(object) => {
                object.properties.iter().fold(Flow::None, |flow, entry| {
                    let item = match entry {
                        ObjectPropertyKind::ObjectProperty(prop) => self.flow(&prop.value),
                        ObjectPropertyKind::SpreadProperty(spread) => self.flow(&spread.argument),
                        _ => Flow::None,
                    };
                    flow.combine(item)
                })
            }
            Expression::ConditionalExpression(_) | Expression::LogicalExpression(_) => {
                self.origin(expression).flow()
            }
            _ => Flow::None,
        }
    }
}

impl Origin<'_> {
    pub(super) fn flow(&self) -> Flow {
        match self {
            Self::Value(flow) => *flow,
            Self::Arguments(values) => Flow::collect(values),
            Self::Targets(targets) => targets.flow,
            Self::Unknown => Flow::None,
        }
    }
}
