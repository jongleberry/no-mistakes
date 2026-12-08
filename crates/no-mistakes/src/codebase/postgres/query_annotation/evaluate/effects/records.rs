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
        self.rewrite_exposed_record_identities(&records);
    }

    pub(in crate::codebase::postgres::query_annotation::evaluate) fn replay_exposed_records(
        &mut self,
        records: &FxHashSet<*const ()>,
    ) {
        self.exposed_record_identities
            .extend(records.iter().copied());
        self.rewrite_exposed_record_identities(records);
    }

    fn rewrite_exposed_record_identities(&mut self, records: &FxHashSet<*const ()>) {
        let mut rewrites = FxHashMap::default();
        let mut containment = FxHashMap::default();
        for scope in &mut self.scopes {
            for value in scope.values_mut() {
                expose_records(value, records, &mut rewrites, &mut containment);
            }
        }
        for slots in self.argument_objects.values_mut() {
            for value in slots.iter_mut() {
                expose_records(value, records, &mut rewrites, &mut containment);
            }
        }
        for slots in self.argument_extra_slots.values_mut() {
            for value in slots.values_mut() {
                expose_records(value, records, &mut rewrites, &mut containment);
            }
        }
        for value in self.builder_updates.values_mut() {
            expose_records(value, records, &mut rewrites, &mut containment);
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

#[cfg(test)]
#[path = "records/tests.rs"]
mod tests;

mod rewrite;
use rewrite::rewrite_records;
