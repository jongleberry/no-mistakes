use super::super::value::Values;
use super::super::{Evaluator, Value};
use crate::fx::{fx_set, FxHashSet};
use std::path::PathBuf;

impl<F: Fn(&str, &std::path::Path) -> Option<PathBuf>> Evaluator<'_, F> {
    pub(super) fn invalidate_exposed_records(&mut self, values: &[Value]) {
        if !self.files.values().any(|file| file.facts.precise_records) {
            return;
        }
        let mut records = fx_set();
        let mut visited_values = fx_set();
        let mut visited_arrays = fx_set();
        for value in values {
            self.collect_exposed_records(
                value,
                &mut records,
                &mut visited_values,
                &mut visited_arrays,
            );
        }
        if records.is_empty() {
            return;
        }
        for scope in &mut self.scopes {
            if !scope.values().any(|value| contains_record(value, &records)) {
                continue;
            }
            for value in scope.values_mut() {
                expose_records(value, &records);
            }
        }
        for slots in self.argument_objects.values_mut() {
            if !slots.iter().any(|value| contains_record(value, &records)) {
                continue;
            }
            for value in slots.iter_mut() {
                expose_records(value, &records);
            }
        }
        for slots in self.argument_extra_slots.values_mut() {
            for value in slots.values_mut() {
                expose_records(value, &records);
            }
        }
        for value in self.builder_updates.values_mut() {
            expose_records(value, &records);
        }
    }

    fn collect_exposed_records(
        &self,
        value: &Value,
        records: &mut FxHashSet<*const ()>,
        visited_values: &mut FxHashSet<*const ()>,
        visited_arrays: &mut FxHashSet<u64>,
    ) {
        match value {
            Value::Promise(inner) | Value::Evaluated(inner, _) => {
                self.collect_exposed_records(inner, records, visited_values, visited_arrays);
            }
            Value::Aggregate(values)
            | Value::References(values)
            | Value::Object(values)
            | Value::Record(values, _)
            | Value::Joined(values)
            | Value::Possible(values) => {
                if matches!(value, Value::Record(..)) {
                    records.insert(values.identity());
                }
                if visited_values.insert(values.identity()) {
                    for value in values.iter() {
                        self.collect_exposed_records(
                            value,
                            records,
                            visited_values,
                            visited_arrays,
                        );
                    }
                }
            }
            Value::Arguments(id) | Value::Array(id) if visited_arrays.insert(*id) => {
                let slots = self
                    .argument_slots(*id)
                    .map(|(_, value)| value)
                    .collect::<Vec<_>>();
                for value in slots {
                    self.collect_exposed_records(value, records, visited_values, visited_arrays);
                }
            }
            _ => {}
        }
    }
}

fn contains_record(value: &Value, records: &FxHashSet<*const ()>) -> bool {
    match value {
        Value::Record(values, _) if records.contains(&values.identity()) => true,
        Value::Promise(inner) | Value::Evaluated(inner, _) => contains_record(inner, records),
        Value::Aggregate(values)
        | Value::References(values)
        | Value::Object(values)
        | Value::Record(values, _)
        | Value::Joined(values)
        | Value::Possible(values) => values.iter().any(|value| contains_record(value, records)),
        _ => false,
    }
}

fn expose_records(value: &mut Value, records: &FxHashSet<*const ()>) {
    if matches!(value, Value::Record(values, _) if records.contains(&values.identity())) {
        let Value::Record(values, _) = value.clone() else {
            unreachable!()
        };
        let mut values = values;
        expose_values(&mut values, records);
        *value = Value::Object(values);
        return;
    }
    match value {
        Value::Promise(inner) | Value::Evaluated(inner, _) => expose_records(inner, records),
        Value::Aggregate(values)
        | Value::References(values)
        | Value::Object(values)
        | Value::Record(values, _)
        | Value::Joined(values)
        | Value::Possible(values) => expose_values(values, records),
        _ => {}
    }
}

fn expose_values(values: &mut Values, records: &FxHashSet<*const ()>) {
    for value in values.iter_mut() {
        expose_records(value, records);
    }
}
