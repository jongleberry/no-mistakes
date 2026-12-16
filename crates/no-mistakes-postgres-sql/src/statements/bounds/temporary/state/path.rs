//! Explicit schema membership narrows physical DDL without guessing resolution.
use super::State;
use crate::decoded_parts;
use crate::idents::ident_key;
use sqlparser::ast::{Expr, Value};
use std::collections::BTreeSet;

#[derive(Clone)]
pub(in super::super) struct Snapshot {
    temp_first: bool,
    unknown_path: bool,
    earlier_schemas: Option<Vec<String>>,
    search_path: Option<Vec<String>>,
    pg_catalog_first: bool,
}

impl State {
    pub fn project_path(&self, item: &mut crate::statements::SqlBoundItem) {
        item.pg_catalog_first = self.pg_catalog_first;
        item.qualified_values.retain(|(qualified, _)| {
            let parts = decoded_parts(qualified);
            self.pg_catalog_first && item.possible_temporary.is_none()
                && matches!(self.search_path.as_deref(), Some([_, owner, ..]) if parts.first() == Some(owner) && owner != "pg_temp")
        });
    }

    pub fn save_path(&mut self) {
        self.local_path.get_or_insert_with(|| Snapshot {
            temp_first: self.temp_first,
            unknown_path: self.unknown_path,
            earlier_schemas: self.earlier_schemas.clone(),
            search_path: self.search_path.clone(),
            pg_catalog_first: self.pg_catalog_first,
        });
    }

    pub fn restore_path(&mut self) {
        if let Some(saved) = self.local_path.take() {
            self.temp_first = saved.temp_first;
            self.unknown_path = saved.unknown_path;
            self.earlier_schemas = saved.earlier_schemas;
            self.search_path = saved.search_path;
            self.pg_catalog_first = saved.pg_catalog_first;
        }
    }

    // A dynamic setting can invalidate the operator binding without
    // establishing any replacement path. Preserve the separate DDL facts.
    pub fn observe_settings(
        &mut self,
        statement: &sqlparser::ast::Statement,
        in_transaction: bool,
    ) {
        if !self.pg_catalog_first
            && !self
                .local_path
                .as_ref()
                .is_some_and(|saved| saved.pg_catalog_first)
        {
            return;
        }
        use crate::schema_state::extract::search_path::{
            count_search_path_set_configs, is_provably_unevaluated_select,
        };
        use sqlparser::ast::{SetExpr, Statement};
        let (calls, session) = match statement {
            Statement::Call(_) | Statement::Execute { .. } => (1, true),
            Statement::Query(query) if matches!(query.body.as_ref(), SetExpr::Select(select) if query.limit_clause.is_none() && query.fetch.is_none() && query.order_by.is_none() && is_provably_unevaluated_select(select)) =>
            {
                // A data-changing CTE executes even if the projection never runs.
                count_search_path_set_configs(&query.with)
            }
            _ => count_search_path_set_configs(statement),
        };
        if calls == 0 {
            return;
        }
        if session {
            if let Some(saved) = &mut self.local_path {
                saved.pg_catalog_first = false;
            }
        } else if in_transaction {
            self.save_path();
        } else {
            return;
        }
        self.pg_catalog_first = false;
    }
}

impl State {
    pub fn restore_physical(&mut self, name: &str) {
        let parts = decoded_parts(name);
        let Some(relation) = parts.last() else {
            return;
        };
        let schema = (parts.len() >= 2).then(|| &parts[parts.len() - 2]);
        if let Some(schema) = schema {
            self.removed_shadows
                .remove(&(schema.clone(), relation.clone()));
        }
        if self.relations.contains_key(relation)
            && self
                .earlier_schemas
                .as_ref()
                .is_some_and(|earlier| schema.is_none_or(|schema| earlier.contains(schema)))
        {
            // A physical CREATE can restore a shadow after the snapshot. Its success
            // and namespace are not catalog facts, so keep later temp reads uncertain.
            self.uncertain_relations.insert(relation.clone());
        }
    }

    pub fn record_path(&mut self, values: &[Expr]) -> Option<Vec<String>> {
        // SET [LOCAL] search_path TO DEFAULT restores implicit lookup. A
        // quoted identifier named "default" is an ordinary schema instead.
        if matches!(values, [Expr::Identifier(name)] if name.quote_style.is_none() && name.value.eq_ignore_ascii_case("default"))
        {
            self.search_path = Some(Vec::new());
            return Some(Vec::new());
        }
        let known = values.iter().all(|value| match value {
            Expr::Identifier(ident) => ident.value != "$user",
            Expr::Value(value) => matches!(value.value, Value::SingleQuotedString(_)),
            _ => false,
        });
        let path = values
            .iter()
            .map(path_value)
            .collect::<Option<Vec<_>>>()
            .map(|parts| parts.into_iter().flatten().collect::<Vec<_>>());
        self.search_path = path
            .as_ref()
            .filter(|parts| known && !parts.is_empty())
            .cloned();
        path
    }

    pub fn ddl_names(&self, name: &str) -> BTreeSet<Vec<String>> {
        let parts = decoded_parts(name);
        if let ([relation], Some(path)) = (
            parts.as_slice(),
            self.search_path.as_ref().filter(|p| !p.is_empty()),
        ) {
            // Both implicit namespaces remain eligible even when omitted from SET.
            path.iter()
                .map(String::as_str)
                .chain(["pg_catalog", "pg_temp"])
                .map(|schema| vec![schema.to_owned(), relation.clone()])
                .collect()
        } else {
            BTreeSet::from([parts])
        }
    }
}

fn path_value(value: &Expr) -> Option<Vec<String>> {
    match value {
        Expr::Identifier(ident)
            if ident.value != "$user"
                && (ident.quote_style.is_some()
                    || !ident.value.eq_ignore_ascii_case("default")) =>
        {
            Some(vec![ident_key(ident)])
        }
        // This placeholder expands to the session user's schema, which a catalog
        // without role evidence cannot prove absent before pg_temp.
        Expr::Identifier(ident) if ident.value == "$user" => Some(vec!["$user".into()]),
        Expr::Value(value) => match &value.value {
            // SET parses a quoted SQL value as one schema name, even if it contains
            // commas or double quotes. Only commas between SQL values separate paths.
            Value::SingleQuotedString(raw) if raw.is_empty() => None,
            Value::SingleQuotedString(raw) if !raw.contains('$') => Some(vec![raw.clone()]),
            Value::Number(raw, _) => Some(vec![raw.clone()]),
            _ => None,
        },
        _ => None,
    }
}
