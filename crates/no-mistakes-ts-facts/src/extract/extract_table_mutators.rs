impl ImportCollector {
    fn record_table_mutator(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(member) =
            crate::syntax_helpers::unwrap_ts_wrappers(&call.callee)
        else {
            return;
        };
        let keys = match (
            self.unbound_name(&member.object),
            member.property.name.as_str(),
        ) {
            (Some("Object"), "assign") => self.assign_write_keys(&call.arguments),
            (Some("Reflect"), "set") => self.keyed_write_keys(&call.arguments, false),
            (Some("Object" | "Reflect"), "defineProperty") => {
                self.keyed_write_keys(&call.arguments, true)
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
                if !self.is_plain_data(&prop.value) {
                    keys.push(extract_value_flow::write_targets::property_key(&prop.key));
                }
            }
        }
        keys
    }

    fn keyed_write_keys(&self, args: &[Argument<'_>], descriptor: bool) -> Vec<Option<String>> {
        if args
            .iter()
            .any(|arg| matches!(arg, Argument::SpreadElement(_)))
        {
            return vec![None];
        }
        let plain = args.get(2).and_then(Argument::as_expression).is_some_and(|v| {
            if descriptor {
                self.is_plain_descriptor(v)
            } else {
                self.is_plain_data(v)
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
                ) && self.is_plain_data(&prop.value)
            })
        })
    }
}
