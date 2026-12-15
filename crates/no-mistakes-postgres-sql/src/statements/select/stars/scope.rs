mod resolve;

use super::super::super::predicates::base_table;
use crate::idents::{ident_key, object_name_identity, relation_part_key};
use crate::star_projection::overlay_derived_columns;
use sqlparser::ast::{TableAlias, TableFactor, TableWithJoins};

#[derive(Clone)]
pub(super) struct BaseRel {
    pub(super) table: String,
    pub(super) alias: Option<String>,
    pub(super) has_column_aliases: bool,
    pub(super) hidden_by_join_alias: bool,
}

#[derive(Clone, Default)]
pub(in crate::statements) struct StarScope {
    pub(super) rels: Vec<BaseRel>,
    pub(super) local_non_base_names: Vec<String>,
    pub(super) explicit_columns: Vec<String>,
    pub(super) has_opaque_relation: bool,
}

impl StarScope {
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
            hidden_by_join_alias: false,
        });
    }

    pub(in crate::statements) fn is_empty(&self) -> bool {
        self.rels.is_empty()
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

    pub(in crate::statements) fn snapshot(&self) -> (usize, usize, usize) {
        (
            self.rels.len(),
            self.local_non_base_names.len(),
            self.explicit_columns.len(),
        )
    }

    pub(in crate::statements) fn apply_join_alias(
        &mut self,
        (before_rels, before_non_base, before_cols): (usize, usize, usize),
        alias: &TableAlias,
    ) {
        let has_col_aliases = !alias.columns.is_empty();
        for rel in &mut self.rels[before_rels..] {
            rel.hidden_by_join_alias = true;
            rel.has_column_aliases |= has_col_aliases;
        }
        self.local_non_base_names.truncate(before_non_base);
        if has_col_aliases {
            self.has_opaque_relation = true;
            self.explicit_columns.truncate(before_cols);
            record_alias_columns(Some(alias), &mut self.explicit_columns);
        }
    }

    pub(super) fn extend_from(&mut self, from: &[TableWithJoins], ctes: &[String]) {
        for table in from {
            self.push_factor(&table.relation, ctes);
            for join in &table.joins {
                self.push_factor(&join.relation, ctes);
            }
        }
    }

    pub(in crate::statements) fn push_factor(&mut self, factor: &TableFactor, ctes: &[String]) {
        match factor {
            TableFactor::Table {
                name,
                alias,
                args: None,
                ..
            } => {
                if base_table(name, ctes).is_some() {
                    let table = object_name_identity(name);
                    if table.is_empty() {
                        return;
                    }
                    let has_column_aliases = alias.as_ref().is_some_and(|a| !a.columns.is_empty());
                    if has_column_aliases {
                        self.has_opaque_relation = true;
                        record_alias_columns(alias.as_ref(), &mut self.explicit_columns);
                    }
                    self.rels.push(BaseRel {
                        table,
                        alias: alias
                            .as_ref()
                            .map(|alias| relation_part_key(&ident_key(&alias.name))),
                        has_column_aliases,
                        hidden_by_join_alias: false,
                    });
                } else {
                    self.has_opaque_relation = true;
                    let key = alias
                        .as_ref()
                        .map(|a| relation_part_key(&ident_key(&a.name)))
                        .unwrap_or_else(|| object_name_identity(name));
                    if !key.is_empty() {
                        self.local_non_base_names.push(key);
                    }
                    record_alias_columns(alias.as_ref(), &mut self.explicit_columns);
                }
            }
            TableFactor::Derived {
                subquery, alias, ..
            } => {
                if let Some(alias) = alias {
                    self.local_non_base_names
                        .push(relation_part_key(&ident_key(&alias.name)));
                }
                let mut alias_cols = Vec::new();
                record_alias_columns(alias.as_ref(), &mut alias_cols);
                if let Some(cols) = overlay_derived_columns(subquery, &alias_cols) {
                    self.explicit_columns.extend(cols);
                } else {
                    self.explicit_columns.extend(alias_cols);
                    self.has_opaque_relation = true;
                }
            }
            TableFactor::NestedJoin {
                table_with_joins,
                alias,
            } => {
                let before = self.snapshot();
                self.extend_from(std::slice::from_ref(table_with_joins), ctes);
                if let Some(alias) = alias {
                    self.apply_join_alias(before, alias);
                }
            }
            TableFactor::Table { alias, .. }
            | TableFactor::Function { alias, .. }
            | TableFactor::TableFunction { alias, .. }
            | TableFactor::UNNEST { alias, .. }
            | TableFactor::JsonTable { alias, .. }
            | TableFactor::XmlTable { alias, .. }
            | TableFactor::OpenJsonTable { alias, .. } => {
                self.has_opaque_relation = true;
                if let Some(alias) = alias {
                    self.local_non_base_names
                        .push(relation_part_key(&ident_key(&alias.name)));
                    record_alias_columns(Some(alias), &mut self.explicit_columns);
                }
            }
            _ => {
                self.has_opaque_relation = true;
            }
        }
    }

    pub(super) fn relation_names(&self) -> Vec<String> {
        self.rels
            .iter()
            .filter(|rel| !rel.has_column_aliases)
            .map(|rel| rel.table.clone())
            .collect()
    }
}

fn record_alias_columns(alias: Option<&TableAlias>, out: &mut Vec<String>) {
    if let Some(alias) = alias {
        out.extend(alias.columns.iter().map(|col| ident_key(&col.name)));
    }
}

#[cfg(test)]
mod tests;
