use super::{
    literal_retry_count, unwrap_ts_wrappers, BranchOutcome, Choice, Choices, Collector, Expression,
    MAX_CONDITIONAL_BRANCHES,
};
use crate::test_reliability::Shape;
use oxc_ast::ast::ObjectExpression;
use oxc_syntax::operator::{LogicalOperator, UnaryOperator};

mod property;
mod result;
use result::retry_shape;

#[derive(Clone)]
struct Path<'a> {
    choices: Choices<'a>,
    uncertain: bool,
    replaceable: bool,
}

enum Value<'a> {
    Count(u64),
    Boolean(bool),
    Undefined,
    Object(&'a ObjectExpression<'a>),
    Unknown,
    // A spread without this key falls through to the preceding property.
    Missing,
}

type Values<'a> = Vec<(Value<'a>, Path<'a>)>;

impl<'a> Collector<'_, 'a> {
    pub(in super::super) fn vitest_value(
        &self,
        value: Option<&'a Expression<'a>>,
        choices: &Choices<'a>,
        certain: bool,
    ) -> Shape {
        let target = "Vitest test.retry";
        let Some(value) = value else {
            return Shape::Retry(target, None);
        };
        let Some((uncertain, _)) = self.enclosing_uncertainty(choices) else {
            return Shape::Retry(target, Some(0));
        };
        let path = Path {
            choices: choices.clone(),
            uncertain,
            replaceable: !certain,
        };
        let mut budget = MAX_CONDITIONAL_BRANCHES;
        let mut counts = Vec::new();
        for (value, path) in self.retry_values(value, path, &mut budget) {
            if let Value::Object(object) = value {
                counts.extend(self.retry_property(object, "count", path, &mut budget));
            } else {
                counts.push((value, path));
            }
        }
        retry_shape(target, counts)
    }

    fn branch_path(
        &self,
        path: &Path<'a>,
        test: &'a Expression<'a>,
        taken: bool,
    ) -> Option<Path<'a>> {
        let mut next = path.clone();
        match self.compare_condition(test, &path.choices) {
            BranchOutcome::Forced(b) => return (b == taken).then_some(next),
            BranchOutcome::Uncomparable => next.uncertain = true,
            BranchOutcome::Both => next.uncertain |= path.choices.is_uncertain(),
        }
        next.choices.push(Choice::new(test, taken));
        Some(next)
    }

    fn retry_values(
        &self,
        expr: &'a Expression<'a>,
        path: Path<'a>,
        budget: &mut usize,
    ) -> Values<'a> {
        if *budget == 0 {
            return vec![(Value::Unknown, path)];
        }
        *budget -= 1;
        let expr = unwrap_ts_wrappers(expr);
        let value = match expr {
            Expression::Identifier(id)
                if id.name == "undefined" && self.bindings.symbol(id).is_none() =>
            {
                Value::Undefined
            }
            Expression::Identifier(id) => match self.bindings.constant_initializer(id) {
                Some(init) => {
                    let mut values = self.retry_values(init, path, budget);
                    // An escaped object may have changed. A primitive held in
                    // an immutable binding cannot change through an alias.
                    if self.is_changed(id) {
                        let immutable = self
                            .bindings
                            .symbol(id)
                            .is_some_and(|s| self.is_immutable_symbol(s));
                        for (value, _) in &mut values {
                            if !immutable || matches!(value, Value::Object(_)) {
                                *value = Value::Unknown;
                            }
                        }
                    }
                    return values;
                }
                _ => Value::Unknown,
            },
            Expression::BooleanLiteral(b) => Value::Boolean(b.value),
            Expression::ConditionalExpression(c) => {
                let mut result = Vec::new();
                for (taken, arm) in [(true, &c.consequent), (false, &c.alternate)] {
                    if let Some(next) = self.branch_path(&path, &c.test, taken) {
                        result.extend(self.retry_values(arm, next, budget));
                    }
                }
                return result;
            }
            Expression::LogicalExpression(l) => {
                let mut result = Vec::new();
                for (left, mut next) in self.retry_values(&l.left, path, budget) {
                    if matches!(left, Value::Unknown | Value::Missing) {
                        result.push((Value::Unknown, next.clone()));
                        if l.operator == LogicalOperator::Coalesce {
                            next.replaceable = true;
                        } else if let Some(branch) =
                            self.branch_path(&next, &l.left, l.operator == LogicalOperator::And)
                        {
                            next = branch;
                        } else {
                            continue;
                        }
                    } else {
                        let truthy = !matches!(
                            left,
                            Value::Undefined | Value::Count(0) | Value::Boolean(false)
                        );
                        let use_right = match l.operator {
                            LogicalOperator::And => truthy,
                            LogicalOperator::Or => !truthy,
                            LogicalOperator::Coalesce => matches!(left, Value::Undefined),
                        };
                        if !use_right {
                            result.push((left, next));
                            continue;
                        }
                    }
                    result.extend(self.retry_values(&l.right, next, budget));
                }
                return result;
            }
            Expression::ObjectExpression(obj) => Value::Object(obj),
            Expression::UnaryExpression(u) if u.operator == UnaryOperator::UnaryPlus => {
                return self.numeric_values(&u.argument, path, budget);
            }
            Expression::CallExpression(call) => {
                if let Some(arg) = self.number_call_arg(call) {
                    return self.numeric_values(arg, path, budget);
                }
                Value::Unknown
            }
            _ => {
                if let Some(member) = expr.as_member_expression() {
                    if let Some(key) = member.static_property_name().and_then(|k| k.as_str()) {
                        return self.retry_member(member.object(), key, false, path, budget);
                    }
                }
                literal_retry_count(expr).map_or(Value::Unknown, Value::Count)
            }
        };
        vec![(value, path)]
    }

    fn numeric_values(
        &self,
        arg: &'a Expression<'a>,
        path: Path<'a>,
        budget: &mut usize,
    ) -> Values<'a> {
        let mut values = self.retry_values(arg, path, budget);
        for (value, _) in &mut values {
            match value {
                Value::Boolean(b) => *value = Value::Count(u64::from(*b)),
                Value::Count(_) => {}
                _ => *value = Value::Unknown,
            }
        }
        values
    }
}
