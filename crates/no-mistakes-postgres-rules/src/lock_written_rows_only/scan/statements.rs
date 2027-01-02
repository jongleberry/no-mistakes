use no_mistakes_postgres_engine::{
    embedded::scoped_bindings::TransactionCallbacks, statements::lock_writes::DdlEvent,
    EmbeddedSqlCall, SchemaCatalog, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn group(
    statements: &[SqlStatementFileFacts],
) -> BTreeMap<usize, Vec<&SqlStatementFileFacts>> {
    let mut grouped: BTreeMap<usize, Vec<&SqlStatementFileFacts>> = BTreeMap::new();
    for (index, statement) in statements.iter().filter_map(|statement| {
        statement
            .variant_locations
            .as_ref()
            .map(|locations| (locations.call_index, statement))
    }) {
        grouped.entry(index).or_default().push(statement);
    }
    grouped
}

pub(super) fn unresolved_transactions(
    calls: &[EmbeddedSqlCall],
    grouped: &BTreeMap<usize, Vec<&SqlStatementFileFacts>>,
) -> BTreeSet<u32> {
    let mut unresolved = BTreeSet::new();
    for (index, call) in calls.iter().enumerate() {
        // Resolve executor alternatives only once the SQL effects are available.
        if !call.candidate_transactions.is_empty()
            && (call.is_unanalyzable()
                || grouped.get(&index).is_none_or(|versions| {
                    versions.len() != 1
                        || versions.iter().any(|version| {
                            let facts = &version.lock_writes;
                            version.parse_failed
                                || !facts.writes.is_empty()
                                || facts.transaction_boundary
                                || facts.relation_identity_changed
                                || facts.dynamic_setting_name
                                || !version.setting_uses.is_empty()
                                || facts
                                    .ddl_events
                                    .iter()
                                    .any(|event| !matches!(event, DdlEvent::Read(_)))
                        })
                }))
        {
            unresolved.extend(&call.candidate_transactions);
        }
    }
    unresolved.extend(
        calls
            .iter()
            .enumerate()
            .filter(|(index, call)| {
                ((!call.executor_transaction_known && call.caller_transaction_id.is_none())
                    || call.is_unanalyzable())
                    || grouped.get(index).is_none_or(|versions| {
                        versions.len() != 1
                            || versions.iter().any(|version| {
                                (version.parse_failed && !version.lock_writes.ddl_recovery_complete)
                                    || version
                                        .lock_writes
                                        .writes
                                        .iter()
                                        .any(|write| write.relation.is_none())
                                    || version.lock_writes.transaction_boundary
                                    || version.lock_writes.relation_identity_changed
                                    || version
                                        .setting_uses
                                        .iter()
                                        .any(|setting| setting.name == "search_path")
                                    || (!call.execution_unconditional
                                        && !version.lock_writes.writes.is_empty())
                            })
                    })
            })
            .filter_map(|(_, call)| call.transaction_id.or(call.caller_transaction_id)),
    );
    unresolved
}

pub(super) struct CatalogInvalidations<'a> {
    relations: BTreeSet<&'a str>,
    uncertain_scopes: BTreeSet<u32>,
    changed_catalog_scopes: BTreeSet<u32>,
    callback_parents: &'a rustc_hash::FxHashMap<u32, u32>,
}

impl<'a> CatalogInvalidations<'a> {
    pub(super) fn collect(
        calls: &[EmbeddedSqlCall],
        grouped: &BTreeMap<usize, Vec<&'a SqlStatementFileFacts>>,
        callbacks: &'a TransactionCallbacks,
    ) -> Self {
        let mut invalidations = Self {
            relations: BTreeSet::new(),
            uncertain_scopes: BTreeSet::new(),
            changed_catalog_scopes: BTreeSet::new(),
            callback_parents: &callbacks.parents,
        };
        for &scope in &callbacks.opaque_callers {
            let owner = invalidations.callback_owner(scope);
            invalidations.changed_catalog_scopes.insert(owner);
        }
        for (index, call) in calls.iter().enumerate() {
            let versions = grouped.get(&index).map(Vec::as_slice).unwrap_or_default();
            if call.is_unanalyzable()
                || versions.is_empty()
                || versions.iter().any(|facts| {
                    facts.lock_writes.relation_identity_changed
                        || facts.lock_writes.index_dropped
                        || facts.lock_writes.dynamic_setting_name
                        || facts.parse_failed && !facts.lock_writes.ddl_recovery_complete
                        || facts
                            .setting_uses
                            .iter()
                            .any(|setting| setting.name == "search_path")
                })
            {
                let owner = invalidations.callback_owner(call.execution_scope);
                invalidations.changed_catalog_scopes.insert(owner);
            } else if versions.iter().any(|facts| facts.parse_failed) {
                invalidations.uncertain_scopes.insert(call.execution_scope);
            }
            for change in versions
                .iter()
                .flat_map(|facts| &facts.lock_writes.ddl_events)
            {
                if let DdlEvent::Change(relation) | DdlEvent::DescendantsChanged(relation) = change
                {
                    invalidations
                        .relations
                        .insert(relation_suffix_key(relation));
                }
            }
        }
        invalidations
    }

    pub(super) fn for_lock<'catalog>(
        context: Option<(&'catalog SchemaCatalog, &Self)>,
        call: &EmbeddedSqlCall,
        relation: Option<&str>,
        unresolved: &BTreeSet<u32>,
    ) -> Option<&'catalog SchemaCatalog> {
        let (catalog, invalidations) = context?;
        (call
            .caller_transaction_id
            .is_none_or(|id| !unresolved.contains(&id))
            && invalidations.permits(call, relation))
        .then_some(catalog)
    }

    fn permits(&self, call: &EmbeddedSqlCall, relation: Option<&str>) -> bool {
        !self.uncertain_scopes.contains(&call.execution_scope)
            && (self.changed_catalog_scopes.is_empty()
                || !self
                    .changed_catalog_scopes
                    .contains(&self.callback_owner(call.execution_scope)))
            && relation
                .is_some_and(|relation| !self.relations.contains(relation_suffix_key(relation)))
    }

    fn callback_owner(&self, mut scope: u32) -> u32 {
        while let Some(&parent) = self.callback_parents.get(&scope) {
            scope = parent;
        }
        scope
    }
}
