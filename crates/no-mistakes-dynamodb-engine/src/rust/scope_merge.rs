use super::scope::{BuilderSlot, LocalBuilderEntry};
use super::RustCollector;
use crate::facts::StaticValue;

fn keep_if_eq<T: PartialEq>(target: &mut StaticValue<T>, other: &StaticValue<T>) {
    if target != other {
        *target = StaticValue::Unknown;
    }
}

pub(super) fn merge_local_builder(
    existing: Option<&LocalBuilderEntry>,
    incoming: Option<&LocalBuilderEntry>,
) -> Option<LocalBuilderEntry> {
    let ((ex_fact, ex_pag, ex_accum), (new_fact, new_pag, new_accum)) = (existing?, incoming?);
    if ex_fact.operation != new_fact.operation {
        return None;
    }
    let mut fact = ex_fact.clone();
    keep_if_eq(&mut fact.table, &new_fact.table);
    keep_if_eq(&mut fact.index_name, &new_fact.index_name);
    fact.index_name_specified &= new_fact.index_name_specified;
    keep_if_eq(&mut fact.consistent_read, &new_fact.consistent_read);
    keep_if_eq(
        &mut fact.key_condition_expression,
        &new_fact.key_condition_expression,
    );
    keep_if_eq(&mut fact.filter_expression, &new_fact.filter_expression);
    if fact.expression_attribute_names != new_fact.expression_attribute_names {
        fact.expression_attribute_names.clear();
    }
    keep_if_eq(&mut fact.limit, &new_fact.limit);
    keep_if_eq(&mut fact.batch_size, &new_fact.batch_size);
    fact.batch_min_size = match (fact.batch_min_size, new_fact.batch_min_size) {
        (Some(a), Some(b)) => Some(a.min(b)),
        _ => None,
    };
    keep_if_eq(&mut fact.written_attributes, &new_fact.written_attributes);
    if fact.partition_key_literal != new_fact.partition_key_literal {
        fact.partition_key_literal = None;
    }
    fact.unresolved_builder |= new_fact.unresolved_builder;

    let mut accum = ex_accum.clone();
    accum.dynamic_request_items |= new_accum.dynamic_request_items;
    accum.dynamic_transact_items |= new_accum.dynamic_transact_items;
    for (table, count) in &mut accum.request_item_tables {
        *count = new_accum
            .request_item_tables
            .get(table)
            .and_then(|other| (*count).zip(*other).map(|(a, b)| a.min(b)));
    }
    Some((fact, *ex_pag || *new_pag, accum))
}

impl<'a> RustCollector<'a> {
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

    pub(super) fn assign_local_builder(&mut self, name: &str, entry: Option<LocalBuilderEntry>) {
        let last = self.local_builder_scopes.len().saturating_sub(1);
        let mut hit_outer = false;
        for idx in (0..self.local_builder_scopes.len()).rev() {
            let Some(slot) = self.local_builder_scopes[idx].get_mut(name) else {
                continue;
            };
            if idx == last {
                slot.entry = entry.clone();
                if slot.declared {
                    return;
                }
                continue;
            }
            hit_outer = true;
            slot.entry = merge_local_builder(slot.entry.as_ref(), entry.as_ref());
            if slot.declared {
                break;
            }
        }
        if hit_outer {
            if let Some(current) = self.local_builder_scopes.last_mut() {
                current.entry(name.to_owned()).or_insert(BuilderSlot {
                    entry,
                    declared: false,
                });
            }
        }
    }
}
