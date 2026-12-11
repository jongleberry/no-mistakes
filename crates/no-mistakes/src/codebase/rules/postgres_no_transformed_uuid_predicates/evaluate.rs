use crate::codebase::postgres::statements::SqlTransformedColumnUseFact;
mod anchored;
mod expression_indexes;
mod ownership;
#[path = "view_columns.rs"]
pub(super) mod view_columns;
use crate::codebase::postgres::{SchemaCatalog, SqlBranchJudgment};
use expression_indexes::IndexEvidence;
pub(super) use expression_indexes::UNOBSERVED_EXPRESSION_INDEX;
use ownership::ColumnOwner;
use std::collections::BTreeMap;
use view_columns::ColumnUuid;

pub(super) struct Columns<'a> {
    catalog: &'a SchemaCatalog,
    expression_indexes: expression_indexes::IndexCache,
    check_transformed_joins: bool,
    tables: BTreeMap<&'a str, BTreeMap<String, ColumnUuid>>,
}
impl<'a> Columns<'a> {
    pub(super) fn new(catalog: &'a SchemaCatalog) -> Self {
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
    pub(super) fn with_transformed_joins(mut self, enabled: bool) -> Self {
        self.check_transformed_joins = enabled;
        self
    }

    pub(super) fn resolve<'source>(
        &'source self,
        use_: &'source SqlTransformedColumnUseFact,
    ) -> Result<(&'source str, bool), &'static str> {
        if let Some(peer) = &use_.comparison_peer {
            return self.resolve_comparison(use_, peer);
        }
        let owner =
            self.resolve_owner(&use_.table, &use_.column, use_.candidate_tables.as_deref())?;
        let drives_uuid_probe = use_.driving_probe.as_ref().is_some_and(|probe| {
            self.resolve_owner(
                &probe.table,
                &probe.column,
                probe.candidate_tables.as_deref(),
            )
            .is_ok_and(|owner| {
                owner.column.probe_key
                    && (probe.table.is_empty()
                        || self.catalog.same_relation(&probe.table, owner.table)
                        || self
                            .catalog
                            .view_relation(&probe.table)
                            .is_some_and(|view| view.name == owner.table))
            })
        });
        if !owner.column.uuid || drives_uuid_probe {
            return Ok((owner.table, false));
        }
        let anchor = self.anchor_index(use_);
        if anchor == IndexEvidence::Usable {
            return Ok((owner.table, false));
        }
        if use_.outer_join_residual {
            return Err("outer-join-residual-filter");
        }
        anchor
            .max(self.expression_index(use_, owner))
            .rewrite_needed(owner.table)
    }
    fn resolve_expression_owner<'source>(
        &'source self,
        use_: &'source SqlTransformedColumnUseFact,
    ) -> Result<ColumnOwner<'source>, &'static str> {
        let owner =
            self.resolve_owner(&use_.table, &use_.column, use_.candidate_tables.as_deref())?;
        if self.references_match(use_, owner.table) {
            Ok(owner)
        } else {
            Err("unresolved-column-owner")
        }
    }

    fn references_match(&self, use_: &SqlTransformedColumnUseFact, table: &str) -> bool {
        !use_.expression_relations.is_empty()
            && use_.expression_relations.iter().all(|reference| {
                self.resolve_owner(
                    &reference.table,
                    &reference.column,
                    reference.candidate_tables.as_deref(),
                )
                .is_ok_and(|owner| owner.table == table)
            })
    }

    pub(super) fn judge(&self, uses: &[SqlTransformedColumnUseFact]) -> SqlBranchJudgment {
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
    let parts = crate::codebase::postgres::decoded_parts(data_type);
    matches!(parts.as_slice(), [name] if name == "uuid")
        || matches!(parts.as_slice(), [schema, name] if schema == "pg_catalog" && name == "uuid")
}
