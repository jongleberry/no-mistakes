use crate::codebase::postgres::statements::SqlTransformedColumnUseFact;
mod anchored;
mod expression_indexes;
#[path = "view_columns.rs"]
pub(super) mod view_columns;
use crate::codebase::postgres::{SchemaCatalog, SqlBranchJudgment};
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

    pub(super) fn resolve(
        &self,
        use_: &SqlTransformedColumnUseFact,
    ) -> Result<(&'a str, bool), &'static str> {
        if let Some(peer) = &use_.comparison_peer {
            if !self.check_transformed_joins {
                return Ok(("", false));
            }
            let table = self.resolve_expression_owner(use_)?;
            let other_table = self.resolve_expression_owner(peer)?;
            let supported = (use_.index_operand && self.anchored(use_))
                || (peer.index_operand && self.anchored(peer))
                || self.may_use_expression_index(use_, table)
                || self.may_use_expression_index(peer, other_table);
            return Ok((table, !supported));
        }
        let (table, col) =
            self.resolve_owner(&use_.table, &use_.column, use_.candidate_tables.as_deref())?;
        let drives_uuid_probe = use_.driving_probe.as_ref().is_some_and(|probe| {
            self.resolve_owner(
                &probe.table,
                &probe.column,
                probe.candidate_tables.as_deref(),
            )
            .is_ok_and(|(table, probe_col)| {
                probe_col.probe_key
                    && (probe.table.is_empty()
                        || self.catalog.same_relation(&probe.table, table)
                        || self
                            .catalog
                            .view_relation(&probe.table)
                            .is_some_and(|view| view.name == table))
            })
        });
        if !col.uuid || drives_uuid_probe || self.anchored(use_) {
            return Ok((table, false));
        }
        if use_.outer_join_residual {
            return Err("outer-join-residual-filter");
        }
        Ok((table, !self.may_use_expression_index(use_, table)))
    }
    fn resolve_expression_owner(
        &self,
        use_: &SqlTransformedColumnUseFact,
    ) -> Result<&'a str, &'static str> {
        let (table, _) =
            self.resolve_owner(&use_.table, &use_.column, use_.candidate_tables.as_deref())?;
        if self.references_match(use_, table) {
            Ok(table)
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
                .is_ok_and(|(owner, _)| owner == table)
            })
    }

    fn resolve_owner(
        &self,
        table: &str,
        column: &str,
        candidates: Option<&[String]>,
    ) -> Result<(&'a str, ColumnUuid), &'static str> {
        if !table.is_empty() {
            let name = self.name(table).ok_or("unresolved-column-owner")?;
            let col = self
                .column_type(table, name, column)?
                .ok_or("unresolved-column-owner")?;
            return Ok((name, col));
        }
        let candidates = candidates.ok_or("unresolved-column-owner")?;
        let mut owner = None;
        for candidate in candidates {
            let table = self.name(candidate).ok_or("unresolved-column-owner")?;
            if let Some(col) = self.column_type(candidate, table, column)? {
                if owner.is_some() {
                    return Err("ambiguous-column-owner");
                }
                owner = Some((table, col));
            }
        }
        owner.ok_or("unresolved-column-owner")
    }
    fn name(&self, table: &str) -> Option<&'a str> {
        self.catalog
            .bounded_relation(table)
            .map(|relation| relation.name.as_str())
            .or_else(|| {
                self.catalog
                    .view_relation(table)
                    .map(|view| view.name.as_str())
            })
            .or_else(|| {
                self.catalog
                    .builtin_relation(table)
                    .map(|relation| relation.name)
            })
    }
    fn column_type(
        &self,
        table: &str,
        name: &str,
        column: &str,
    ) -> Result<Option<ColumnUuid>, &'static str> {
        if let Some(col) = self
            .tables
            .get(name)
            .and_then(|columns| columns.get(column))
        {
            return Ok(Some(*col));
        }
        if let Some(builtin) = self.catalog.builtin_relation(table) {
            return builtin
                .column_presence(column)
                .map(|present| present.then_some(ColumnUuid::direct(false)))
                .ok_or("unresolved-column-owner");
        }
        if self.catalog.view_relation(table).is_some()
            && self
                .catalog
                .view_column_names(table)
                .is_none_or(|columns| columns.contains(column))
        {
            return Err("unresolved-column-owner");
        }
        Ok(None)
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
