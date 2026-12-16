use super::{BaseRel, StarScope, TableWithJoins};
impl StarScope {
    pub(in crate::statements) fn mutation(tables: &[TableWithJoins], ctes: &[String]) -> Self {
        let mut scope = Self::default();
        if let Some((target, reads)) = tables.split_first() {
            scope.push_factor(&target.relation, &[]);
            for join in &target.joins {
                scope.push_factor(&join.relation, ctes);
            }
            scope.extend_from(reads, ctes);
        }
        scope
    }

    pub(in crate::statements) fn from_from(from: &[TableWithJoins], ctes: &[String]) -> Self {
        let mut scope = Self::default();
        scope.extend_from(from, ctes);
        scope
    }

    pub(in crate::statements) fn from_target_table(table: String, alias: Option<String>) -> Self {
        let mut scope = Self::default();
        scope.push_base_rel(table, alias);
        scope
    }

    pub(in crate::statements) fn push_base_rel(&mut self, table: String, alias: Option<String>) {
        if table.is_empty() {
            return;
        }
        self.rels.push(BaseRel {
            table,
            alias,
            has_column_aliases: false,
            column_aliases: Vec::new(),
            hidden_by_join_alias: false,
        });
    }

    pub(in crate::statements) fn is_empty(&self) -> bool {
        self.rels.is_empty()
            && self.join_aliases.is_empty()
            && self.local_non_base_names.is_empty()
            && self.explicit_columns.is_empty()
            && !self.has_opaque_relation
    }

    pub(in crate::statements) fn with_outer(local: Self, outer: &[Self]) -> Vec<Self> {
        let mut combined = Vec::with_capacity(outer.len() + 1);
        if !local.is_empty() {
            combined.push(local);
        }
        combined.extend(outer.iter().cloned());
        combined
    }
}
