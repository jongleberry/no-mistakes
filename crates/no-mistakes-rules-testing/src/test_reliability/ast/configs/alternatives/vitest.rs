use super::{
    literal_retry_count, unwrap_ts_wrappers, BranchOutcome, Choice, Choices, Collector, Expression,
    MAX_CONDITIONAL_BRANCHES,
};
use crate::test_reliability::{Position, Shape};
use oxc_ast::ast::ObjectExpression;
use oxc_syntax::operator::{LogicalOperator, UnaryOperator};

mod property;

#[derive(Default)]
struct Values<'a> {
    readable: Vec<Value<'a>>,
    unread: bool,
}

enum Value<'a> {
    Count(u64),
    Undefined,
    Object(&'a ObjectExpression<'a>, Choices<'a>),
}

impl<'a> Values<'a> {
    fn unknown() -> Self {
        Self {
            unread: true,
            ..Self::default()
        }
    }

    fn one(value: Value<'a>) -> Self {
        Self {
            readable: vec![value],
            unread: false,
        }
    }

    fn extend(&mut self, other: Self) {
        self.unread |= other.unread;
        self.readable.extend(other.readable);
    }

    fn shape(self, target: &'static str, certain: bool) -> Shape {
        let mut unread = self.unread;
        let max = self
            .readable
            .into_iter()
            .filter_map(|value| match value {
                Value::Count(n) => Some(n),
                Value::Undefined => Some(0),
                Value::Object(..) => {
                    unread = true;
                    None
                }
            })
            .max();
        match max {
            Some(n) if unread => Shape::PartialRetry(target, n),
            Some(n) if certain => Shape::Retry(target, Some(n)),
            Some(n) => Shape::ReplaceableRetry(target, Some(n)),
            None => Shape::UnreadRetry(target, Position::Test),
        }
    }
}

impl<'a> Collector<'_, 'a> {
    pub(in super::super) fn vitest_value(
        &self,
        value: Option<&'a Expression<'a>>,
        choices: &Choices<'a>,
        certain: bool,
    ) -> Shape {
        let target = "Vitest test.retry";
        let Some(value) = value else {
            return Shape::UnreadRetry(target, Position::Test);
        };
        if self.enclosing_uncertainty(choices).is_none() {
            return Shape::Retry(target, Some(0));
        }
        let mut budget = MAX_CONDITIONAL_BRANCHES;
        let mut values = self.retry_values(value, choices, &mut budget);
        for value in std::mem::take(&mut values.readable) {
            if let Value::Object(object, context) = value {
                let (counts, missing) = self.retry_property(object, "count", &context, &mut budget);
                values.extend(counts);
                values.unread |= missing;
            } else {
                values.readable.push(value);
            }
        }
        values.shape(target, certain)
    }

    fn retry_values(
        &self,
        expr: &'a Expression<'a>,
        choices: &Choices<'a>,
        budget: &mut usize,
    ) -> Values<'a> {
        if *budget == 0 {
            return Values::unknown();
        }
        *budget -= 1;
        let expr = unwrap_ts_wrappers(expr);
        match expr {
            Expression::Identifier(id)
                if id.name == "undefined" && self.bindings.symbol(id).is_none() =>
            {
                Values::one(Value::Undefined)
            }
            Expression::Identifier(id) => match self.bindings.constant_initializer(id) {
                Some(init) if !self.is_changed(id) => self.retry_values(init, choices, budget),
                _ => Values::unknown(),
            },
            Expression::ConditionalExpression(c) => {
                let outcome = self.compare_condition(&c.test, choices);
                let mut result = Values::default();
                for (taken, arm) in [(true, &c.consequent), (false, &c.alternate)] {
                    if matches!(outcome, BranchOutcome::Forced(b) if b != taken) {
                        continue;
                    }
                    let context = choices.with(Choice::new(&c.test, taken));
                    result.extend(self.retry_values(arm, &context, budget));
                }
                result
            }
            Expression::LogicalExpression(l) => {
                let mut left = self.retry_values(&l.left, choices, budget);
                let mut right = left.unread;
                left.readable.retain(|v| {
                    let truthy = !matches!(v, Value::Undefined | Value::Count(0));
                    let use_right = match l.operator {
                        LogicalOperator::And => truthy,
                        LogicalOperator::Or => !truthy,
                        LogicalOperator::Coalesce => matches!(v, Value::Undefined),
                    };
                    right |= use_right;
                    !use_right
                });
                if right {
                    left.extend(self.retry_values(&l.right, choices, budget));
                }
                left
            }
            Expression::ObjectExpression(obj) => Values::one(Value::Object(obj, choices.clone())),
            Expression::UnaryExpression(u) if u.operator == UnaryOperator::UnaryPlus => {
                self.retry_values(&u.argument, choices, budget)
            }
            Expression::CallExpression(call) => self
                .number_call_arg(call)
                .map_or_else(Values::unknown, |arg| {
                    self.retry_values(arg, choices, budget)
                }),
            _ => {
                if let Some(member) = expr.as_member_expression() {
                    if let Some(key) = member.static_property_name().and_then(|k| k.as_str()) {
                        let (mut values, missing) =
                            self.retry_member(member.object(), key, choices, budget);
                        values.unread |= missing;
                        return values;
                    }
                }
                literal_retry_count(expr)
                    .map_or_else(Values::unknown, |n| Values::one(Value::Count(n)))
            }
        }
    }
}
