use crate::codebase::postgres::idents::{
    ident_key, object_name_identity, relation_part_key, unwrap_expr,
};
use crate::codebase::postgres::{CatalogView, SchemaCatalog};
use sqlparser::ast::{
    Expr, SelectItem, SelectItemQualifiedWildcardKind, SetExpr, TableFactor,
    WildcardAdditionalOptions,
};
use std::collections::{BTreeMap, BTreeSet};
#[path = "view_columns/owners.rs"]
mod owners;

#[derive(Clone, Copy)]
pub(super) struct ColumnUuid {
    pub(super) uuid: bool,
    pub(super) probe_key: bool,
}
impl ColumnUuid {
    pub(super) const fn direct(uuid: bool) -> Self {
        Self {
            uuid,
            probe_key: uuid,
        }
    }
}

pub(super) fn mapped(
    catalog: &SchemaCatalog,
    view: &CatalogView,
    tables: &BTreeMap<&str, BTreeMap<String, ColumnUuid>>,
) -> Option<BTreeMap<String, ColumnUuid>> {
    let direct = from_definition(catalog, view, tables);
    let Some(columns) = &view.columns else {
        return direct.map(|columns| {
            columns
                .into_iter()
                .map(|(name, uuid)| (name, ColumnUuid::direct(uuid)))
                .collect()
        });
    };
    Some(
        columns
            .iter()
            .filter_map(|(name, column)| {
                let direct_uuid = direct.as_ref().and_then(|map| map.get(name)).copied();
                let uuid = if column.data_type.is_empty() {
                    direct_uuid?
                } else {
                    super::is_uuid(&column.data_type)
                };
                Some((
                    name.clone(),
                    ColumnUuid {
                        uuid,
                        probe_key: uuid && direct_uuid.unwrap_or(false),
                    },
                ))
            })
            .collect(),
    )
}

fn from_definition(
    catalog: &SchemaCatalog,
    view: &CatalogView,
    tables: &BTreeMap<&str, BTreeMap<String, ColumnUuid>>,
) -> Option<BTreeMap<String, bool>> {
    let query = catalog.view_query(&view.name)?;
    if query.with.is_some() || !query.pipe_operators.is_empty() {
        return None;
    }
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let [from] = select.from.as_slice() else {
        return None;
    };
    let TableFactor::Table {
        name,
        alias,
        args: None,
        ..
    } = &from.relation
    else {
        return None;
    };
    if alias
        .as_ref()
        .is_some_and(|alias| !alias.columns.is_empty())
    {
        return None;
    }
    let physical = object_name_identity(name);
    let table = catalog.bounded_relation(&physical)?;
    if !catalog.same_relation(&physical, &table.name) {
        return None;
    }
    let columns = tables.get(table.name.as_str())?;
    let qualifier = alias
        .as_ref()
        .map(|alias| relation_part_key(&ident_key(&alias.name)));
    let joined = owners::joined(&from.joins)?;
    let owns = |owner: &str| {
        !joined.contains(owner)
            && qualifier.as_ref().map_or_else(
                || catalog.same_relation(owner, &table.name),
                |alias| alias == owner,
            )
    };
    project_columns(&select.projection, columns, owns, !from.joins.is_empty())
}

fn project_columns(
    projection: &[SelectItem],
    columns: &BTreeMap<String, ColumnUuid>,
    owns: impl Fn(&str) -> bool,
    joined: bool,
) -> Option<BTreeMap<String, bool>> {
    let mut mapped = BTreeMap::new();
    let mut outputs = BTreeSet::new();
    for item in projection {
        match item {
            SelectItem::Wildcard(options) if plain_star(options) && !joined => {
                append_star(&mut mapped, &mut outputs, columns)?;
                continue;
            }
            SelectItem::QualifiedWildcard(
                SelectItemQualifiedWildcardKind::ObjectName(name),
                options,
            ) if plain_star(options) => {
                let owner = object_name_identity(name);
                if !owns(&owner) {
                    return None;
                }
                append_star(&mut mapped, &mut outputs, columns)?;
                continue;
            }
            _ => {}
        }
        let (expr, output) = match item {
            SelectItem::UnnamedExpr(expr) => (expr, None),
            SelectItem::ExprWithAlias { expr, alias } => (expr, Some(ident_key(alias))),
            _ => return None,
        };
        if let Some(output) = &output {
            if !outputs.insert(output.clone()) {
                return None;
            }
        }
        let parts = match unwrap_expr(expr) {
            Expr::Identifier(ident) => vec![ident_key(ident)],
            Expr::CompoundIdentifier(parts) => parts.iter().map(ident_key).collect(),
            _ => continue,
        };
        let column = parts.last()?;
        if output.is_none() && !outputs.insert(column.clone()) {
            return None;
        }
        if parts.len() > 1 {
            let owner = parts[..parts.len() - 1]
                .iter()
                .map(|part| relation_part_key(part))
                .collect::<Vec<_>>()
                .join(".");
            if !owns(&owner) {
                continue;
            }
        } else if joined {
            continue;
        }
        if let Some(column_uuid) = columns.get(column) {
            let output = output.unwrap_or_else(|| column.clone());
            mapped.insert(output, column_uuid.probe_key);
        }
    }
    Some(mapped)
}

fn plain_star(options: &WildcardAdditionalOptions) -> bool {
    options.opt_ilike.is_none()
        && options.opt_exclude.is_none()
        && options.opt_except.is_none()
        && options.opt_replace.is_none()
        && options.opt_rename.is_none()
        && options.opt_alias.is_none()
}

fn append_star(
    mapped: &mut BTreeMap<String, bool>,
    outputs: &mut BTreeSet<String>,
    columns: &BTreeMap<String, ColumnUuid>,
) -> Option<()> {
    for (column, column_uuid) in columns {
        if !outputs.insert(column.clone()) {
            return None;
        }
        mapped.insert(column.clone(), column_uuid.probe_key);
    }
    Some(())
}
