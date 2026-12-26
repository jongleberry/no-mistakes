use super::scope::LocalBuilderEntry;
use super::RustCollector;
use crate::fact_merge::merge_facts;
use crate::facts::{DynamoOperationFact, StaticValue};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn merge_local_builder(
    existing: Option<&LocalBuilderEntry>,
    incoming: Option<&LocalBuilderEntry>,
) -> Option<LocalBuilderEntry> {
    let ((ex_fact, ex_pag, ex_accum), (new_fact, new_pag, new_accum)) = (existing?, incoming?);
    if ex_fact.operation != new_fact.operation {
        return None;
    }
    let mut fact = merge_facts(ex_fact, new_fact);
    let mut accum = ex_accum.clone();
    // Preserve base-table reads separately from dynamic and named indexes.
    accum.indexes = super::builder::joined_indexes(ex_fact, ex_accum, new_fact, new_accum);
    accum.dynamic_request_items |= new_accum.dynamic_request_items;
    accum.dynamic_transact_items |= new_accum.dynamic_transact_items;
    accum.dynamic_item |= new_accum.dynamic_item;
    join_written_attributes(&mut fact, ex_fact, new_fact, accum.dynamic_item);
    for (table, count) in &mut accum.request_item_tables {
        *count = new_accum
            .request_item_tables
            .get(table)
            .and_then(|other| (*count).zip(*other).map(|(a, b)| a.min(b)));
    }
    Some((fact, *ex_pag || *new_pag, accum))
}

/// An attribute counts as written only when every path writes it. The literals
/// of all paths stay, because each of them can be the one that is sent.
fn join_written_attributes(
    fact: &mut DynamoOperationFact,
    a: &DynamoOperationFact,
    b: &DynamoOperationFact,
    dynamic: bool,
) {
    let on_both: BTreeSet<String> = match (&a.written_attributes, &b.written_attributes) {
        (StaticValue::Known(a), StaticValue::Known(b)) if !dynamic => {
            a.intersection(b).cloned().collect()
        }
        _ => BTreeSet::new(),
    };
    fact.written_attributes = if on_both.is_empty() {
        StaticValue::Unknown
    } else {
        StaticValue::Known(on_both)
    };
    let mut literals: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in [a, b] {
        for (name, value) in &path.written_string_attributes {
            literals
                .entry(name.clone())
                .or_default()
                .insert(value.clone());
        }
        for (name, values) in &path.path_string_attributes {
            let known = literals.entry(name.clone()).or_default();
            known.extend(values.iter().cloned());
        }
    }
    fact.written_string_attributes
        .retain(|name, value| b.written_string_attributes.get(name) == Some(value));
    let agreed = &fact.written_string_attributes;
    literals.retain(|name, _| !agreed.contains_key(name));
    fact.path_string_attributes = literals;
}

impl RustCollector<'_> {
    pub(super) fn assign_client_var(&mut self, name: &str, is_client: bool) {
        let last = self.client_var_scopes.len().saturating_sub(1);
        for (idx, scope) in self.client_var_scopes.iter_mut().enumerate().rev() {
            if let Some(slot) = scope.get_mut(name) {
                *slot = if idx == last {
                    is_client
                } else {
                    *slot || is_client
                };
                return;
            }
        }
    }

    pub(super) fn assign_var_struct(&mut self, name: &str, ty: Option<String>) {
        let last = self.var_struct_scopes.len().saturating_sub(1);
        for (idx, scope) in self.var_struct_scopes.iter_mut().enumerate().rev() {
            if let Some(existing) = scope.get_mut(name) {
                if idx == last {
                    *existing = ty;
                    return;
                }
                if existing.is_some() && *existing != ty {
                    *existing = None;
                }
                break;
            }
        }
        if let Some(current) = self.var_struct_scopes.last_mut() {
            current.insert(name.to_owned(), ty);
        }
    }
}
