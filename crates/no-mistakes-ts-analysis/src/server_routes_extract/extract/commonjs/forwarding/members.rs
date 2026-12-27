use super::{Calls, Flow, Origin};
use no_mistakes_ts_facts::ast::{member_property_name, property_key_name};
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, Expression, MemberExpression, ObjectExpression,
    ObjectPropertyKind,
};
use std::collections::BTreeMap;

impl Origin<'_> {
    // Object rest copies properties, never the HTTP object itself.
    pub(super) fn rest(self) -> Self {
        match self {
            Self::Value(Flow::Request | Flow::Response) => Self::Unknown,
            other => other,
        }
    }

    pub(super) fn field(&self, key: Option<&str>) -> Self {
        match self {
            Self::Fields(fields, total) => {
                Self::Value(key.and_then(|k| fields.get(k).copied()).unwrap_or(*total))
            }
            Self::Arguments(values) => Self::Value(
                key.and_then(|k| k.parse::<usize>().ok())
                    .and_then(|i| values.get(i).copied())
                    .unwrap_or_default(),
            ),
            _ if self.flow() == Flow::Pair => Self::Value(Flow::Pair),
            _ => self.clone().derived(),
        }
    }
}

impl<'a> Calls<'a> {
    pub(super) fn elements(&self, array: &'a ArrayExpression<'a>) -> Origin<'a> {
        let mut values = Vec::new();
        let mut uncertain = false;
        for item in &array.elements {
            if let ArrayExpressionElement::SpreadElement(spread) = item {
                match self.origin(&spread.argument) {
                    Origin::Arguments(items) => values.extend(items),
                    other => {
                        uncertain = true;
                        values.push(other.flow());
                    }
                }
            } else {
                values.push(
                    item.as_expression()
                        .map_or(Flow::None, |expr| self.flow(expr)),
                );
            }
        }
        if uncertain {
            // A spread of unknown length invalidates subsequent positions.
            return Origin::Fields(BTreeMap::new(), Flow::collect(&values).transformed());
        }
        Origin::Arguments(values)
    }

    // Retain individual fields as well as the aggregate. For example,
    // ctx.req.url is data even when ctx itself carries both HTTP objects.
    pub(super) fn fields(&self, object: &'a ObjectExpression<'a>) -> Origin<'a> {
        let mut fields = BTreeMap::new();
        let mut total = Flow::None;
        for entry in &object.properties {
            let flow = match entry {
                ObjectPropertyKind::ObjectProperty(property) => {
                    let value = self.flow(&property.value);
                    if let Some(key) = property_key_name(&property.key) {
                        fields.insert(key.into_owned(), value);
                    }
                    value
                }
                ObjectPropertyKind::SpreadProperty(spread) => self.flow(&spread.argument),
                _ => Flow::None,
            };
            total = total.combine(flow);
        }
        Origin::Fields(fields, total)
    }

    pub(super) fn member_origin(&self, member: &'a MemberExpression<'a>) -> Origin<'a> {
        self.origin(member.object()).member(member)
    }
}

impl Origin<'_> {
    pub(super) fn member(self, member: &MemberExpression<'_>) -> Self {
        match self {
            Origin::Arguments(values) => {
                let index = match member {
                    MemberExpression::ComputedMemberExpression(access) => {
                        match access.expression.get_inner_expression() {
                            Expression::NumericLiteral(number) => {
                                number.value.to_string().parse().ok()
                            }
                            _ => member_property_name(member)
                                .and_then(|key| key.parse::<usize>().ok()),
                        }
                    }
                    _ => return Origin::Unknown,
                };
                let value = index.map_or_else(
                    || Flow::collect(&values),
                    |i| values.get(i).copied().unwrap_or_default(),
                );
                Origin::Value(value)
            }
            other => other.field(member_property_name(member).as_deref()),
        }
    }
}
