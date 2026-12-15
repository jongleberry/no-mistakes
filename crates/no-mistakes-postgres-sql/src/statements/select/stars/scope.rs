use super::super::super::predicates::base_table;
use super::BaseRel;
use crate::idents::{ident_key, object_name_identity, relation_part_key};
use sqlparser::ast::{Expr, Query, SelectItem, SetExpr, TableAlias, TableFactor, TableWithJoins};

#[derive(Default)]
pub(super) struct StarScope {
    pub(super) rels: Vec<BaseRel>,
    pub(super) local_non_base_names: Vec<String>,
    pub(super) explicit_columns: Vec<String>,
    pub(super) has_opaque_relation: bool,
}

impl StarScope {
    pub(super) fn from_from(from: &[TableWithJoins], ctes: &[String]) -> Self {
        let mut scope = Self::default();
        scope.extend_from(from, ctes);
        scope
    }

    pub(super) fn extend_from(&mut self, from: &[TableWithJoins], ctes: &[String]) {
        for table in from {
            self.push_factor(&table.relation, ctes);
            for join in &table.joins {
                self.push_factor(&join.relation, ctes);
            }
        }
    }

    pub(super) fn push_factor(&mut self, factor: &TableFactor, ctes: &[String]) {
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
                    self.rels.push(BaseRel {
                        table,
                        alias: alias
                            .as_ref()
                            .map(|alias| relation_part_key(&ident_key(&alias.name))),
                    });
                    record_alias_columns(alias.as_ref(), &mut self.explicit_columns);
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
                if alias.as_ref().is_some_and(|a| !a.columns.is_empty()) {
                    record_alias_columns(alias.as_ref(), &mut self.explicit_columns);
                } else if let Some(cols) = derived_output_columns(subquery) {
                    self.explicit_columns.extend(cols);
                } else {
                    self.has_opaque_relation = true;
                }
            }
            TableFactor::NestedJoin {
                table_with_joins, ..
            } => {
                self.extend_from(std::slice::from_ref(table_with_joins), ctes);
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
        self.rels.iter().map(|rel| rel.table.clone()).collect()
    }
}

fn record_alias_columns(alias: Option<&TableAlias>, out: &mut Vec<String>) {
    if let Some(alias) = alias {
        out.extend(alias.columns.iter().map(|col| ident_key(&col.name)));
    }
}

fn derived_output_columns(query: &Query) -> Option<Vec<String>> {
    let mut body = query.body.as_ref();
    while let SetExpr::Query(inner) = body {
        body = &inner.body;
    }
    let SetExpr::Select(select) = body else {
        return None;
    };
    let mut cols = Vec::with_capacity(select.projection.len());
    for item in &select.projection {
        match item {
            SelectItem::ExprWithAlias { alias, .. } => cols.push(ident_key(alias)),
            SelectItem::UnnamedExpr(Expr::Identifier(id)) => cols.push(ident_key(id)),
            SelectItem::UnnamedExpr(Expr::CompoundIdentifier(parts)) => {
                cols.push(ident_key(parts.last()?));
            }
            SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(..) => return None,
            _ => {}
        }
    }
    Some(cols)
}
