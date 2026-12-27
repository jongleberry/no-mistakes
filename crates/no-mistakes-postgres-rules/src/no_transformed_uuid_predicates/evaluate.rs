use no_mistakes_postgres_sql::statements::SqlTransformedColumnUseFact;
mod anchored;
mod expression_indexes;
mod ownership;
#[path = "view_columns.rs"]
pub(super) mod view_columns;
use expression_indexes::IndexEvidence;
pub use expression_indexes::UNOBSERVED_EXPRESSION_INDEX;
pub(super) use expression_indexes::UNOBSERVED_RUNTIME_INDEX_INVENTORY;
use no_mistakes_postgres_engine::{SchemaCatalog, SqlBranchJudgment, SqlResidualReason};
use ownership::ColumnOwner;
use std::collections::BTreeMap;
use view_columns::ColumnUuid;

pub struct Columns<'a> {
    catalog: &'a SchemaCatalog,
    expression_indexes: expression_indexes::IndexCache,
    check_transformed_joins: bool,
    tables: BTreeMap<&'a str, BTreeMap<String, ColumnUuid>>,
}
impl<'a> Columns<'a> {
    pub fn new(catalog: &'a SchemaCatalog) -> Self {
        let mut tables: BTreeMap<_, _> = catalog
            .tables()
            .map(|table| {
                let cols = table
                    .columns
                    .iter()
                    .map(|c| (c.name.clone(), ColumnUuid::direct(is_uuid(&c.data_type))))
                    .collect();
                (table.name.as_str(), cols)
            })
            .collect();
        for view in catalog.views() {
            if let Some(columns) = view_columns::mapped(catalog, view, &tables) {
                tables.insert(view.name.as_str(), columns);
            }
        }
        Self {
            catalog,
            tables,
            expression_indexes: Default::default(),
            check_transformed_joins: false,
        }
    }
    pub fn with_transformed_joins(mut self, enabled: bool) -> Self {
        self.check_transformed_joins = enabled;
        self
    }

    /// Whether `use_` is unresolved and a migration could declare one of its relations.
    pub fn needs_table_facts(&self, use_: &SqlTransformedColumnUseFact) -> bool {
        let application = |use_: &SqlTransformedColumnUseFact| {
            let named = (!use_.table.is_empty()).then(|| std::slice::from_ref(&use_.table));
            named
                .or(use_.candidate_tables.as_deref())
                .unwrap_or_default()
                .iter()
                .any(|table| crate::relations::unknown_user_table(self.catalog, table))
        };
        self.resolve(use_).is_err()
            && (application(use_) || use_.comparison_peer.as_deref().is_some_and(application))
    }

    pub fn resolve<'source>(
        &'source self,
        use_: &'source SqlTransformedColumnUseFact,
    ) -> Result<(&'source str, bool), SqlResidualReason> {
        if let Some(peer) = &use_.comparison_peer {
            return self.resolve_comparison(use_, peer);
        }
        let owner =
            self.resolve_owner(&use_.table, &use_.column, use_.candidate_tables.as_deref())?;
        if use_.transformation == "outer-bound" || !owner.column.uuid {
            return Ok((owner.table, false));
        }
        let probe = self.probe_index(use_);
        if probe == IndexEvidence::Usable {
            return Ok((owner.table, false));
        }
        let access = probe.max(self.anchor_index(use_));
        if access == IndexEvidence::Usable {
            return Ok((owner.table, false));
        }
        if use_.outer_join_residual {
            return Err(SqlResidualReason::OuterJoinResidualFilter);
        }
        access
            .max(self.expression_index(use_, owner))
            .rewrite_needed(owner.table)
    }
    fn probe_index(&self, use_: &SqlTransformedColumnUseFact) -> IndexEvidence {
        let Some(probe) = &use_.driving_probe else {
            return IndexEvidence::Absent;
        };
        let Ok(owner) = self.resolve_owner(
            &probe.table,
            &probe.column,
            probe.candidate_tables.as_deref(),
        ) else {
            return IndexEvidence::Absent;
        };
        if !(probe.table.is_empty()
            || self.catalog.same_relation(&probe.table, owner.table)
            || self
                .catalog
                .view_relation(&probe.table)
                .is_some_and(|view| view.name == owner.table))
        {
            return IndexEvidence::Absent;
        }
        if owner.column.probe_key {
            IndexEvidence::Usable
        } else if owner.runtime
            && owner.column.uuid
            && (!use_.driving_probe_reads_target || use_.driving_probe_anchored)
        {
            IndexEvidence::UnknownRuntimeInventory
        } else {
            IndexEvidence::Absent
        }
    }
    fn resolve_expression_owner<'source>(
        &'source self,
        use_: &'source SqlTransformedColumnUseFact,
    ) -> Result<ColumnOwner<'source>, SqlResidualReason> {
        let owner =
            self.resolve_owner(&use_.table, &use_.column, use_.candidate_tables.as_deref())?;
        if self.references_match(use_, owner.table) {
            Ok(owner)
        } else {
            Err(SqlResidualReason::UnresolvedColumnOwner)
        }
    }

    fn references_match(&self, use_: &SqlTransformedColumnUseFact, table: &str) -> bool {
        self.expression_owners_match(use_, table).unwrap_or(false)
    }

    fn expression_owners_match(
        &self,
        use_: &SqlTransformedColumnUseFact,
        table: &str,
    ) -> Result<bool, SqlResidualReason> {
        let mut unresolved = None;
        for reference in use_.expression_relations.iter() {
            match self.resolve_owner(
                &reference.table,
                &reference.column,
                reference.candidate_tables.as_deref(),
            ) {
                Ok(owner) if owner.table != table => return Ok(false),
                Err(reason) => unresolved = Some(reason),
                _ => {}
            }
        }
        unresolved.map_or(Ok(!use_.expression_relations.is_empty()), Err)
    }

    pub fn judge(&self, uses: &[SqlTransformedColumnUseFact]) -> SqlBranchJudgment {
        let mut unknown = None;
        for use_ in uses {
            match self.resolve(use_) {
                Ok((_, true)) => return SqlBranchJudgment::violation(true),
                Err(reason) => unknown = Some(reason),
                _ => {}
            }
        }
        unknown.map_or_else(SqlBranchJudgment::clear, SqlBranchJudgment::abstain)
    }
}
// Type and key policy live here, independently of syntactic predicate extraction.
fn is_uuid(data_type: &str) -> bool {
    let parts = no_mistakes_postgres_sql::decoded_parts(data_type);
    matches!(parts.as_slice(), [name] if name == "uuid")
        || matches!(parts.as_slice(), [schema, name] if schema == "pg_catalog" && name == "uuid")
}
