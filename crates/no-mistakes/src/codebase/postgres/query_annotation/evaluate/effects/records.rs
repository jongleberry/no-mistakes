use super::super::value::Values;
use super::super::{Evaluator, Value};
use crate::fx::{fx_set, FxHashMap, FxHashSet};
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
        self.exposed_record_identities
            .extend(records.iter().copied());
        let mut rewrites = FxHashMap::default();
        let mut containment = FxHashMap::default();
        for scope in &mut self.scopes {
            for value in scope.values_mut() {
                expose_records(value, &records, &mut rewrites, &mut containment);
            }
        }
        for slots in self.argument_objects.values_mut() {
            for value in slots.iter_mut() {
                expose_records(value, &records, &mut rewrites, &mut containment);
            }
        }
        for slots in self.argument_extra_slots.values_mut() {
            for value in slots.values_mut() {
                expose_records(value, &records, &mut rewrites, &mut containment);
            }
        }
        for value in self.builder_updates.values_mut() {
            expose_records(value, &records, &mut rewrites, &mut containment);
        }
    }

    pub(in super::super) fn rewrite_exposed_record_values(&self, values: &mut Values) {
        if self.exposed_record_identities.is_empty() {
            return;
        }
        let mut rewrites = FxHashMap::default();
        let mut containment = FxHashMap::default();
        for value in values.iter_mut() {
            expose_records(
                value,
                &self.exposed_record_identities,
                &mut rewrites,
                &mut containment,
            );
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

fn expose_records(
    value: &mut Value,
    records: &FxHashSet<*const ()>,
    rewrites: &mut FxHashMap<*const (), Values>,
    containment: &mut FxHashMap<*const (), bool>,
) {
    *value = rewrite_records(value, records, rewrites, containment);
}

fn rewrite_records(
    value: &Value,
    records: &FxHashSet<*const ()>,
    rewrites: &mut FxHashMap<*const (), Values>,
    containment: &mut FxHashMap<*const (), bool>,
) -> Value {
    match value {
        Value::Promise(inner) => Value::Promise(Box::new(rewrite_records(
            inner,
            records,
            rewrites,
            containment,
        ))),
        Value::Evaluated(inner, complete) => Value::Evaluated(
            Box::new(rewrite_records(inner, records, rewrites, containment)),
            *complete,
        ),
        Value::Aggregate(values) => {
            Value::Aggregate(rewrite_values(values, records, rewrites, containment))
        }
        Value::References(values) => {
            Value::References(rewrite_values(values, records, rewrites, containment))
        }
        Value::Object(values) => {
            Value::Object(rewrite_values(values, records, rewrites, containment))
        }
        Value::Record(values, keys) if records.contains(&values.identity()) => {
            Value::Object(rewrite_values(values, records, rewrites, containment))
        }
        Value::Record(values, keys) => Value::Record(
            rewrite_values(values, records, rewrites, containment),
            keys.clone(),
        ),
        Value::Joined(values) => {
            Value::Joined(rewrite_values(values, records, rewrites, containment))
        }
        Value::Possible(values) => {
            Value::Possible(rewrite_values(values, records, rewrites, containment))
        }
        _ => value.clone(),
    }
}

fn rewrite_values(
    values: &Values,
    records: &FxHashSet<*const ()>,
    rewrites: &mut FxHashMap<*const (), Values>,
    containment: &mut FxHashMap<*const (), bool>,
) -> Values {
    let identity = values.identity();
    if let Some(rewritten) = rewrites.get(&identity) {
        return rewritten.clone();
    }
    let rewritten = if contains_values(values, records, containment) {
        Values::from(
            values
                .iter()
                .map(|value| rewrite_records(value, records, rewrites, containment))
                .collect::<Vec<_>>(),
        )
    } else {
        values.clone()
    };
    rewrites.insert(identity, rewritten.clone());
    rewritten
}

fn contains_values(
    values: &Values,
    records: &FxHashSet<*const ()>,
    containment: &mut FxHashMap<*const (), bool>,
) -> bool {
    let identity = values.identity();
    if let Some(contained) = containment.get(&identity) {
        return *contained;
    }
    let contained = values
        .iter()
        .any(|value| contains_record(value, records, containment));
    containment.insert(identity, contained);
    contained
}

fn contains_record(
    value: &Value,
    records: &FxHashSet<*const ()>,
    containment: &mut FxHashMap<*const (), bool>,
) -> bool {
    match value {
        Value::Record(values, _) if records.contains(&values.identity()) => true,
        Value::Promise(inner) | Value::Evaluated(inner, _) => {
            contains_record(inner, records, containment)
        }
        Value::Aggregate(values)
        | Value::References(values)
        | Value::Object(values)
        | Value::Record(values, _)
        | Value::Joined(values)
        | Value::Possible(values) => contains_values(values, records, containment),
        _ => false,
    }
}

#[cfg(test)]
#[path = "records/tests.rs"]
mod tests;
