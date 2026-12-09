mod unnest;

use super::columns::{partial_alias_columns, projection_columns};
use super::sql_name;
use super::Scan;
use crate::idents::{ident_key, object_name_ident};
use crate::statements::table_function::{explicit_composite_unnest_array, scalar_factor_columns};
use sqlparser::ast::{TableAlias, TableFactor};

pub(super) fn has_function_arguments(factor: &TableFactor) -> bool {
    matches!(
        factor,
        TableFactor::Table { args: Some(_), .. }
            | TableFactor::Function { .. }
            | TableFactor::TableFunction { .. }
            | TableFactor::UNNEST { .. }
    )
}

impl Scan {
    pub(super) fn add_factor(&mut self, factor: &TableFactor) {
        let cte = match factor {
            TableFactor::Table { name, .. } if self.is_cte(name) => object_name_ident(name)
                .and_then(|name| self.ctes.get(&ident_key(name)))
                .cloned(),
            _ => None,
        };
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        match factor {
            TableFactor::Table {
                name, alias, args, ..
            } => {
                let own = alias
                    .as_ref()
                    .map(|alias| ident_key(&alias.name))
                    .or_else(|| object_name_ident(name).map(ident_key));
                if args.is_some() {
                    record_function_factor(factor, alias.as_ref(), own, frame);
                    return;
                }
                if let Some(own) = own {
                    frame.scope.whole_rows.insert(own.clone());
                    frame.scope.relations.insert(vec![own]);
                }
                if alias.is_none() {
                    frame.scope.relations.insert(
                        name.0
                            .iter()
                            .filter_map(|part| part.as_ident())
                            .map(ident_key)
                            .collect(),
                    );
                }
                let columns =
                    if let Some(alias) = alias.as_ref().filter(|alias| !alias.columns.is_empty()) {
                        Some(
                            alias
                                .columns
                                .iter()
                                .map(|column| ident_key(&column.name))
                                .collect(),
                        )
                    } else if let Some(columns) = cte {
                        columns
                    } else {
                        frame
                            .scope
                            .record_base_table(sql_name(name), alias.is_some());
                        return;
                    };
                match columns {
                    Some(columns) => frame.scope.columns.extend(columns),
                    None => frame.scope.foreign = true,
                }
            }
            TableFactor::Function { name, alias, .. } => {
                let own = alias
                    .as_ref()
                    .map(|alias| ident_key(&alias.name))
                    .or_else(|| object_name_ident(name).map(ident_key));
                record_function_factor(factor, alias.as_ref(), own, frame);
            }
            TableFactor::Derived {
                subquery, alias, ..
            } => {
                if let Some(alias) = alias {
                    let name = ident_key(&alias.name);
                    frame.scope.whole_rows.insert(name.clone());
                    frame.scope.relations.insert(vec![name]);
                }
                let columns = match alias.as_ref().filter(|alias| !alias.columns.is_empty()) {
                    Some(alias) => partial_alias_columns(subquery, alias),
                    None => projection_columns(subquery),
                };
                match columns {
                    Some(columns) => frame.scope.columns.extend(columns),
                    None => frame.scope.foreign = true,
                }
            }
            TableFactor::UNNEST {
                alias,
                array_exprs,
                with_ordinality,
                ..
            } => {
                frame.add_unnest(alias, array_exprs, *with_ordinality);
            }
            // The factors inside a parenthesized join are visited on their own.
            TableFactor::NestedJoin {
                alias: Some(alias), ..
            } => {
                let name = ident_key(&alias.name);
                frame.scope.whole_rows.insert(name.clone());
                frame.scope.relations.insert(vec![name]);
                // A relation alias alone preserves child output names. Only explicit
                // column renaming makes their catalog ownership unavailable here.
                frame.scope.foreign |= !alias.columns.is_empty();
            }
            TableFactor::NestedJoin { alias: None, .. } => {}
            _ => frame.scope.foreign = true,
        }
    }
}

fn record_function_factor(
    factor: &TableFactor,
    alias: Option<&TableAlias>,
    own: Option<String>,
    frame: &mut super::Frame,
) {
    if let Some(own) = &own {
        if !explicit_composite_unnest_array(factor) {
            frame.scope.whole_rows.insert(own.clone());
        }
        frame.scope.relations.insert(vec![own.clone()]);
    }
    if let Some(columns) = function_factor_columns(factor, alias, frame) {
        frame.scope.columns.extend(columns);
    } else {
        frame.scope.foreign = true;
    }
}

fn function_factor_columns(
    factor: &TableFactor,
    alias: Option<&TableAlias>,
    frame: &mut super::Frame,
) -> Option<std::collections::BTreeSet<String>> {
    if let Some(columns) = scalar_factor_columns(factor) {
        return Some(columns.into_iter().collect());
    }
    let definitions = alias
        .map(|alias| alias.columns.as_slice())
        .unwrap_or_default();
    let names = definitions.iter().map(|column| ident_key(&column.name));
    if !definitions.is_empty() && definitions.iter().all(|column| column.data_type.is_some()) {
        return Some(names.collect());
    }
    frame.scope.columns.extend(names);
    frame.scope.unresolved_function_layout = true;
    None
}
