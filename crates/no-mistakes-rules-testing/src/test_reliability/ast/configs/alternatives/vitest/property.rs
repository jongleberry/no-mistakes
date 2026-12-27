use super::{Collector, Expression, Path, Value, Values};
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{ObjectExpression, ObjectPropertyKind};

impl<'a> Collector<'_, 'a> {
    pub(super) fn retry_member(
        &self,
        expr: &'a Expression<'a>,
        key: &str,
        spread: bool,
        path: Path<'a>,
        budget: &mut usize,
    ) -> Values<'a> {
        let mut result = Vec::new();
        for (value, mut path) in self.retry_values(expr, path, budget) {
            match value {
                Value::Object(obj) => result.extend(self.retry_property(obj, key, path, budget)),
                Value::Unknown if spread => {
                    result.push((Value::Unknown, path.clone()));
                    path.replaceable = true;
                    result.push((Value::Missing, path));
                }
                Value::Unknown => result.push((Value::Unknown, path)),
                _ => result.push((Value::Missing, path)),
            }
        }
        result
    }

    // Only paths where the later spread omitted the key reach earlier entries.
    pub(super) fn retry_property(
        &self,
        obj: &'a ObjectExpression<'a>,
        key: &str,
        path: Path<'a>,
        budget: &mut usize,
    ) -> Values<'a> {
        let mut result = Vec::new();
        let mut pending = vec![path];
        for entry in obj.properties.iter().rev() {
            if pending.is_empty() {
                break;
            }
            if *budget == 0 {
                result.extend(pending.drain(..).map(|p| (Value::Unknown, p)));
                break;
            }
            *budget -= 1;
            let (name, value) = match entry {
                ObjectPropertyKind::SpreadProperty(s) => {
                    for path in std::mem::take(&mut pending) {
                        for (value, next) in self.retry_member(&s.argument, key, true, path, budget)
                        {
                            if matches!(value, Value::Missing) {
                                pending.push(next);
                            } else {
                                result.push((value, next));
                            }
                        }
                    }
                    continue;
                }
                ObjectPropertyKind::ObjectProperty(p) => {
                    (property_key_name(&p.key), Some(&p.value))
                }
                ObjectPropertyKind::MethodProperty(m) => (property_key_name(&m.key), None),
            };
            match name.as_deref() {
                Some(name) if name == key => {
                    for path in pending.drain(..) {
                        if let Some(expr) = value {
                            result.extend(self.retry_values(expr, path, budget));
                        } else {
                            result.push((Value::Unknown, path));
                        }
                    }
                }
                None => {
                    for path in &mut pending {
                        result.push((Value::Unknown, path.clone()));
                        path.replaceable = true;
                    }
                }
                _ => {}
            }
        }
        result.extend(pending.into_iter().map(|p| (Value::Missing, p)));
        result
    }
}
