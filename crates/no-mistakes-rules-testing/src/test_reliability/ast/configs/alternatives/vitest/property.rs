use super::{Choices, Collector, Expression, Value, Values};
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{ObjectExpression, ObjectPropertyKind};

impl<'a> Collector<'_, 'a> {
    pub(super) fn retry_member(
        &self,
        expr: &'a Expression<'a>,
        key: &str,
        choices: &Choices<'a>,
        budget: &mut usize,
    ) -> (Values<'a>, bool) {
        let mut values = self.retry_values(expr, choices, budget);
        let mut missing = values.unread;
        for value in std::mem::take(&mut values.readable) {
            if let Value::Object(obj, context) = value {
                let (props, absent) = self.retry_property(obj, key, &context, budget);
                values.extend(props);
                missing |= absent;
            } else {
                missing = true;
            }
        }
        (values, missing)
    }

    // Scan backwards. Only a spread that can omit the key leaves earlier values reachable.
    pub(super) fn retry_property(
        &self,
        obj: &'a ObjectExpression<'a>,
        key: &str,
        choices: &Choices<'a>,
        budget: &mut usize,
    ) -> (Values<'a>, bool) {
        let mut result = Values::default();
        for entry in obj.properties.iter().rev() {
            match entry {
                ObjectPropertyKind::SpreadProperty(s) => {
                    let (values, missing) = self.retry_member(&s.argument, key, choices, budget);
                    result.extend(values);
                    if !missing {
                        return (result, false);
                    }
                }
                ObjectPropertyKind::ObjectProperty(p) => match property_key_name(&p.key).as_deref()
                {
                    Some(name) if name == key => {
                        result.extend(self.retry_values(&p.value, choices, budget));
                        return (result, false);
                    }
                    None => result.unread = true,
                    _ => {}
                },
                ObjectPropertyKind::MethodProperty(m) => match property_key_name(&m.key).as_deref()
                {
                    Some(name) if name == key => {
                        result.unread = true;
                        return (result, false);
                    }
                    None => result.unread = true,
                    _ => {}
                },
            }
        }
        (result, true)
    }
}
