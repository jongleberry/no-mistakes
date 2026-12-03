use super::super::table::query_columns;
use crate::fx::FxHashMap;
use crate::idents::ident_key;
use crate::output_label::{cte_single_outputs, OuterCteOutputs, SingleOutput};
use sqlparser::ast::{Query, TableAlias};

#[derive(Clone, Default)]
pub(in crate::statements::keyed_lookups) struct CteEntry {
    pub(in crate::statements::keyed_lookups) columns: Option<Vec<String>>,
    pub(in crate::statements::keyed_lookups) explicit_aliases: Vec<String>,
    pub(in crate::statements::keyed_lookups) single_output: Option<SingleOutput>,
}

impl CteEntry {
    pub(in crate::statements::keyed_lookups) fn resolved_columns(
        &self,
        alias: Option<&TableAlias>,
    ) -> Option<Vec<String>> {
        let columns = self.columns.as_ref()?;
        Some(
            columns
                .iter()
                .enumerate()
                .map(|(index, column)| {
                    alias
                        .and_then(|alias| alias.columns.get(index))
                        .map_or_else(|| column.clone(), |name| ident_key(&name.name))
                })
                .collect(),
        )
    }

    pub(in crate::statements::keyed_lookups) fn alias_columns(
        &self,
        alias: Option<&TableAlias>,
    ) -> Vec<String> {
        let alias_columns: Vec<_> = alias
            .into_iter()
            .flat_map(|alias| &alias.columns)
            .map(|column| ident_key(&column.name))
            .collect();
        let len = self.explicit_aliases.len().max(alias_columns.len());
        (0..len)
            .filter_map(|index| {
                alias_columns
                    .get(index)
                    .or_else(|| self.explicit_aliases.get(index))
                    .cloned()
            })
            .collect()
    }
}

#[derive(Default)]
pub(in crate::statements::keyed_lookups) struct CteScope {
    entries: FxHashMap<String, CteEntry>,
    pending: FxHashMap<*const Query, (String, CteEntry)>,
}

impl CteScope {
    pub(in crate::statements::keyed_lookups) fn new_with_outer(
        query: &Query,
        outer: Option<OuterCteOutputs<'_>>,
    ) -> Self {
        let mut scope = Self::default();
        let Some(with) = &query.with else {
            return scope;
        };
        let outputs = cte_single_outputs(query, outer);
        for (index, (cte, (name, single_output))) in
            with.cte_tables.iter().zip(&outputs).enumerate()
        {
            let visible = if with.recursive {
                &outputs[..]
            } else {
                &outputs[..index]
            };
            let lookup = |target: &str| {
                visible
                    .iter()
                    .rev()
                    .find(|(candidate, _)| candidate == target)
                    .map_or_else(|| outer.and_then(|f| f(target)), |(_, out)| out.clone())
            };
            let entry = CteEntry {
                columns: query_columns(&cte.query, Some(&cte.alias), Some(&lookup), None),
                explicit_aliases: cte
                    .alias
                    .columns
                    .iter()
                    .map(|column| ident_key(&column.name))
                    .collect(),
                single_output: single_output.clone(),
            };
            if with.recursive {
                scope.entries.insert(name.clone(), entry);
            } else {
                scope.pending.insert(
                    std::ptr::from_ref(cte.query.as_ref()),
                    (name.clone(), entry),
                );
            }
        }
        scope
    }

    pub(in crate::statements::keyed_lookups) fn entry(&self, name: &str) -> Option<&CteEntry> {
        self.entries.get(name)
    }

    pub(in crate::statements::keyed_lookups) fn finish_child(&mut self, query: *const Query) {
        if let Some((name, entry)) = self.pending.remove(&query) {
            self.entries.insert(name, entry);
        }
    }
}

pub(in crate::statements::keyed_lookups) trait CteResolver {
    fn resolve(&self, name: &str) -> Option<&CteEntry>;
}

impl CteResolver for [CteScope] {
    fn resolve(&self, name: &str) -> Option<&CteEntry> {
        self.iter().rev().find_map(|cte| cte.entry(name))
    }
}

impl CteResolver for () {
    fn resolve(&self, _: &str) -> Option<&CteEntry> {
        None
    }
}

pub(in crate::statements::keyed_lookups) struct ScopedCtes<'a> {
    pub(in crate::statements::keyed_lookups) local: &'a [CteScope],
    pub(in crate::statements::keyed_lookups) outer: &'a dyn CteResolver,
}

impl<'a> ScopedCtes<'a> {
    pub(in crate::statements::keyed_lookups) fn new(
        local: &'a [CteScope],
        outer: &'a dyn CteResolver,
    ) -> Self {
        Self { local, outer }
    }

    pub(in crate::statements::keyed_lookups) fn contains(&self, name: &str) -> bool {
        self.resolve(name).is_some()
    }

    pub(in crate::statements::keyed_lookups) fn single_output(
        &self,
        name: &str,
    ) -> Option<SingleOutput> {
        self.resolve(name)
            .and_then(|entry| entry.single_output.clone())
    }
}

impl CteResolver for ScopedCtes<'_> {
    fn resolve(&self, name: &str) -> Option<&CteEntry> {
        self.local
            .resolve(name)
            .or_else(|| self.outer.resolve(name))
    }
}
