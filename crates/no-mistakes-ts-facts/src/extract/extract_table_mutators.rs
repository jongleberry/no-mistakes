impl ImportCollector {
    fn record_table_mutator(&mut self, call: &CallExpression<'_>) {
        if !self.collects_table_calls() {
            return;
        }
        let Expression::StaticMemberExpression(member) =
            crate::syntax_helpers::unwrap_ts_wrappers(&call.callee)
        else {
            return;
        };
        let keys = match (
            self.unbound_name(&member.object),
            member.property.name.as_str(),
        ) {
            (Some("Object"), "assign") => {
                let keys = self.assign_write_keys(&call.arguments);
                if keys.is_empty() {
                    self.table_calls.facts.data_writes.insert(call.span.end);
                }
                keys
            }
            (Some("Reflect"), "set") => self.keyed_write_keys(&call.arguments, false),
            (Some("Object" | "Reflect"), "defineProperty") => {
                self.keyed_write_keys(&call.arguments, true)
            }
            (Some("Object"), "defineProperties") => self.define_properties_keys(&call.arguments),
            (_, "push" | "unshift") if is_member_target(&member.object) => {
                self.array_mutator_keys(&call.arguments, 0, false)
            }
            (_, "fill") if is_member_target(&member.object) => {
                self.array_mutator_keys(&call.arguments, 0, true)
            }
            (_, "splice") if is_member_target(&member.object) => {
                self.array_mutator_keys(&call.arguments, 2, false)
            }
            _ => return,
        };
        self.table_calls
            .facts
            .mutator_writes
            .insert((call.span.start, call.span.end), keys);
    }

    fn assign_write_keys(&self, args: &[Argument<'_>]) -> Vec<Option<String>> {
        let mut keys = Vec::new();
        for arg in args.iter().skip(1) {
            let Some(Expression::ObjectExpression(obj)) = arg
                .as_expression()
                .map(crate::syntax_helpers::unwrap_ts_wrappers)
            else {
                return vec![None];
            };
            for prop in &obj.properties {
                let ObjectPropertyKind::ObjectProperty(prop) = prop else {
                    return vec![None];
                };
                if !self.is_plain_write_value(&prop.value, 0) {
                    keys.push(extract_value_flow::write_targets::property_key(&prop.key));
                }
            }
        }
        keys
    }

    fn define_properties_keys(&self, args: &[Argument<'_>]) -> Vec<Option<String>> {
        if args.iter().any(|a| matches!(a, Argument::SpreadElement(_))) {
            return vec![None];
        }
        let Some(Expression::ObjectExpression(map)) = args
            .get(1)
            .and_then(Argument::as_expression)
            .map(crate::syntax_helpers::unwrap_ts_wrappers)
        else {
            return vec![None];
        };
        let mut keys = Vec::new();
        for prop in &map.properties {
            let ObjectPropertyKind::ObjectProperty(prop) = prop else {
                return vec![None];
            };
            if !self.is_plain_descriptor(&prop.value) {
                keys.push(extract_value_flow::write_targets::property_key(&prop.key));
            }
        }
        keys
    }

    fn keyed_write_keys(&self, args: &[Argument<'_>], descriptor: bool) -> Vec<Option<String>> {
        if args.iter().any(|a| matches!(a, Argument::SpreadElement(_))) {
            return vec![None];
        }
        let plain = args
            .get(2)
            .and_then(Argument::as_expression)
            .is_some_and(|v| {
                if descriptor {
                    self.is_plain_descriptor(v)
                } else {
                    self.is_plain_write_value(v, 0)
                }
            });
        if plain {
            return Vec::new();
        }
        vec![args
            .get(1)
            .and_then(Argument::as_expression)
            .and_then(extract_value_flow::write_targets::static_key)]
    }

    fn is_plain_descriptor(&self, expr: &Expression<'_>) -> bool {
        let Expression::ObjectExpression(desc) = crate::syntax_helpers::unwrap_ts_wrappers(expr)
        else {
            return false;
        };
        desc.properties.iter().all(|prop| {
            let ObjectPropertyKind::ObjectProperty(prop) = prop else {
                return false;
            };
            extract_value_flow::write_targets::property_key(&prop.key).is_some_and(|key| {
                matches!(
                    key.as_str(),
                    "value" | "writable" | "enumerable" | "configurable"
                ) && self.is_plain_write_value(&prop.value, 0)
            })
        })
    }

    fn array_mutator_keys(
        &self,
        args: &[Argument<'_>],
        skip: usize,
        only_first: bool,
    ) -> Vec<Option<String>> {
        if args.iter().any(|a| matches!(a, Argument::SpreadElement(_))) {
            return vec![None];
        }
        let values = args
            .iter()
            .skip(skip)
            .take(if only_first { 1 } else { usize::MAX });
        let plain = values.into_iter().all(|arg| {
            arg.as_expression()
                .is_some_and(|expr| self.is_plain_write_value(expr, 0))
        });
        if plain {
            Vec::new()
        } else {
            vec![None]
        }
    }
}

fn is_member_target(expr: &Expression<'_>) -> bool {
    matches!(
        crate::syntax_helpers::unwrap_ts_wrappers(expr),
        Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::ChainExpression(_)
    )
}
