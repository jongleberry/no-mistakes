use super::{format_relation_key, Snapshot};
use no_mistakes_postgres_sql::{
    schema_state::PartitionParent, SchemaCoverageCategory, SchemaRelationKind, SchemaState,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct ParentOmissions<'a> {
    state: &'a SchemaState,
    scope: Option<&'a str>,
    counts: BTreeMap<String, u32>,
    opaque_targets: BTreeSet<(&'a str, &'a str)>,
    opaque_partition_changes: bool,
}

impl<'a> ParentOmissions<'a> {
    pub(super) fn new(
        state: &'a SchemaState,
        scope: Option<&'a str>,
        counts: BTreeMap<String, u32>,
    ) -> Self {
        let mut opaque_partition_changes = false;
        let mut opaque_targets = BTreeSet::new();
        for statement in &state.opaque_statements {
            if statement
                .categories
                .contains(&SchemaCoverageCategory::Partitions)
            {
                if let Some((schema, name)) = &statement.target {
                    opaque_targets.insert((schema.as_str(), name.as_str()));
                } else {
                    opaque_partition_changes = true;
                }
            }
        }
        Self {
            state,
            scope,
            counts,
            opaque_targets,
            opaque_partition_changes,
        }
    }

    // A positive count leaves individual identities ambiguous, but cannot
    // account for more definitely present leaves than the catalog omitted.
    pub(super) fn record_minimums(&self, source: &Snapshot, sql: &mut Snapshot) {
        let mut missing = BTreeMap::<_, u32>::new();
        for ((owner, name), relation) in &self.state.relations {
            if relation.kind != SchemaRelationKind::Table
                || relation.temporary
                || relation.may_be_absent()
                || !relation.coverage.partitions.is_proven()
            {
                continue;
            }
            // Outside the selected schema even a leaf with local keys is omitted.
            if self.scope.is_none_or(|scope| owner == scope) {
                let observed = format_relation_key(owner, name, self.scope);
                if source.tables.contains_key(&observed)
                    || source.views.contains_key(&observed)
                    || !super::super::table::catalog_may_omit(relation, |parent| self.count(parent))
                {
                    continue;
                }
            }
            if let Some(parent) = self.retained_parent(relation.partition_of.as_ref()) {
                *missing.entry(parent).or_default() += 1;
            }
        }
        for ((schema, name), minimum) in missing {
            let parent = PartitionParent::Replayed { schema, name };
            if self.count(parent).is_some_and(|count| count < minimum) {
                let key = format_relation_key(schema, name, sql.schema.as_deref());
                if let Some(table) = sql.tables.get_mut(&key) {
                    table.omitted_partition_leaves = Some(minimum);
                }
            }
        }
    }

    // catalog.sql traverses omitted branches only. An in-scope partitioned
    // parent owns its count even if an older catalog did not supply the field.
    fn retained_parent(
        &self,
        parent: Option<&'a (String, String)>,
    ) -> Option<&'a (String, String)> {
        let mut key = parent?;
        let mut visited = BTreeSet::new();
        while self.scope.is_some_and(|scope| scope != key.0) {
            let branch = self.state.relations.get(key)?;
            if !visited.insert(key)
                || branch.kind != SchemaRelationKind::PartitionedTable
                || branch.may_be_absent()
                || !branch.coverage.partitions.is_proven()
            {
                return None;
            }
            key = branch.partition_of.as_ref()?;
        }
        Some(key)
    }

    pub(super) fn count(&self, parent: PartitionParent<'_>) -> Option<u32> {
        let (schema, name) = match parent {
            PartitionParent::Replayed { schema, name } => (schema, name),
            PartitionParent::Authored(parent) => {
                let schema = parent.schema.as_deref()?;
                if self.authored_identity_can_change(schema, &parent.name) {
                    return None;
                }
                (schema, parent.name.as_str())
            }
        };
        if self.scope.is_some_and(|selected| schema != selected) {
            return None;
        }
        self.counts
            .get(&format_relation_key(schema, name, self.scope))
            .copied()
    }

    fn authored_identity_can_change(&self, schema: &str, name: &str) -> bool {
        // Replay did not bind this reference. A replayed, dropped, or opaque
        // definition can have changed which table the catalog name identifies.
        let key = (schema.to_owned(), name.to_owned());
        self.opaque_partition_changes
            || self.opaque_targets.contains(&(schema, name))
            || self.state.relations.contains_key(&key)
            || self.state.dropped_tables.contains_key(&key)
    }
}
