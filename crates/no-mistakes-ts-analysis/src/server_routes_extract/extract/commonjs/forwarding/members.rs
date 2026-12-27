use super::{Calls, Flow, Origin};
use no_mistakes_ts_facts::ast::{member_property_name, property_key_name};
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, Expression, MemberExpression, ObjectExpression,
    ObjectPropertyKind,
};
use std::collections::BTreeMap;

impl<'a> Calls<'a> {
    pub(super) fn elements(&self, array: &'a ArrayExpression<'a>) -> Origin<'a> {
        let mut values = Vec::new();
        for item in &array.elements {
            if let ArrayExpressionElement::SpreadElement(spread) = item {
                match self.origin(&spread.argument) {
                    Origin::Arguments(items) => values.extend(items),
                    other => values.push(other.flow()),
                }
            } else {
                values.push(
                    item.as_expression()
                        .map_or(Flow::None, |expr| self.flow(expr)),
                );
            }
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
        let owner = self.origin(member.object());
        match owner {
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
            Origin::Fields(fields, total) => {
                let value = member_property_name(member)
                    .and_then(|key| fields.get(key.as_ref()).copied())
                    .unwrap_or(total);
                Origin::Value(value)
            }
            Origin::Value(Flow::Pair) => Origin::Value(Flow::Pair),
            other => other.derived(),
        }
    }
}
