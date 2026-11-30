use super::{SchemaCatalog, TriggerEvent, TriggerTiming};
use std::collections::{BTreeMap, BTreeSet};

mod shape;
mod writers;

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CatalogCountOwners {
    pub table: String,
    pub column: String,
    pub source: String,
    pub trigger: String,
    pub key: String,
    pub view: String,
}

impl SchemaCatalog {
    pub fn count_owners(&self) -> &[CatalogCountOwners] {
        self.projections()
            .count_owners
            .get_or_init(|| self.collect_count_owners())
    }

    fn collect_count_owners(&self) -> Vec<CatalogCountOwners> {
        let mut computed = BTreeMap::<_, Vec<_>>::new();
        for view in self.views().filter(|view| !view.materialized) {
            let Some((table, key)) = self
                .view_query(&view.name)
                .as_deref()
                .and_then(shape::grouped_count)
            else {
                continue;
            };
            if let Some(source) = self.relation(&table) {
                computed
                    .entry((&source.name, key))
                    .or_default()
                    .push(&view.name);
            }
        }
        if computed.is_empty() {
            return Vec::new();
        }

        let Some(effects) = writers::collect(self) else {
            return Vec::new();
        };
        let increments = effects.increments();
        let inheritance_parents: BTreeSet<_> = self
            .tables()
            .flat_map(|table| &table.inherited_from)
            .filter_map(|parent| self.relation(parent).map(|table| &table.name))
            .collect();
        let mut findings = Vec::new();
        for source in self.logical_tables() {
            if inheritance_parents.contains(&source.name) {
                continue;
            }
            for trigger in &source.triggers {
                if !trigger.for_each_row
                    || trigger.timing != TriggerTiming::After
                    || trigger.events != [TriggerEvent::Insert]
                    || trigger.when.is_some()
                {
                    continue;
                }
                let Some(increment) = increments.get(&(&source.name, &trigger.name)) else {
                    continue;
                };
                let Some(parent) = self.relation(&increment.table) else {
                    continue;
                };
                let has_foreign_key = source.foreign_keys.iter().any(|fk| {
                    fk.validated
                        && fk.columns == [increment.source_key.as_str()]
                        && fk.referenced_columns == [increment.parent_key.as_str()]
                        && self
                            .relation(&fk.referenced_table)
                            .is_some_and(|table| table.name == parent.name)
                });
                if !has_foreign_key
                    || !parent
                        .columns
                        .iter()
                        .any(|column| column.name == increment.counter)
                {
                    continue;
                }
                if let Some(views) = computed.get(&(&source.name, increment.source_key.clone())) {
                    findings.extend(views.iter().map(|view| CatalogCountOwners {
                        table: parent.name.clone(),
                        column: increment.counter.clone(),
                        source: source.name.clone(),
                        trigger: trigger.name.clone(),
                        key: increment.source_key.clone(),
                        view: (*view).clone(),
                    }));
                }
            }
        }
        findings.retain(|finding| effects.counts.has_one(&finding.table, &finding.column));
        findings.sort();
        findings.dedup();
        findings
    }
}
