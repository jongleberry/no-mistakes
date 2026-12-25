use super::scope::LocalBuilderEntry;
use super::RustCollector;
use crate::fact_merge::merge_facts;

pub(super) fn merge_local_builder(
    existing: Option<&LocalBuilderEntry>,
    incoming: Option<&LocalBuilderEntry>,
) -> Option<LocalBuilderEntry> {
    let ((ex_fact, ex_pag, ex_accum), (new_fact, new_pag, new_accum)) = (existing?, incoming?);
    if ex_fact.operation != new_fact.operation {
        return None;
    }
    let fact = merge_facts(ex_fact, new_fact);
    let mut accum = ex_accum.clone();
    // Preserve base-table reads separately from dynamic and named indexes.
    accum.indexes = super::builder::joined_indexes(ex_fact, ex_accum, new_fact, new_accum);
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
