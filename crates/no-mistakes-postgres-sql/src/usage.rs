use sqlparser::ast::{DataType, SetExpr, Statement, Visit};
use std::collections::BTreeSet;

mod details;
mod visitor;

/// Conservative catalog references projected from a prepared SQL program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SqlCatalogUsage {
    pub relations: BTreeSet<String>,
    pub columns: BTreeSet<String>,
    pub enums: BTreeSet<String>,
    pub functions: BTreeSet<String>,
    pub positional_writes: BTreeSet<String>,
    pub writes: BTreeSet<(String, String)>,
    pub has_wildcard: bool,
    skip_function_relation: Option<String>,
    relation_names: BTreeSet<String>,
    bare_columns: BTreeSet<String>,
}

impl SqlCatalogUsage {
    pub fn collect(statements: &[Statement]) -> Self {
        let mut usage = Self::default();
        for statement in statements {
            let mut statement = statement;
            while let Statement::Explain {
                statement: inner, ..
            }
            | Statement::Prepare {
                statement: inner, ..
            } = statement
            {
                statement = inner;
            }
            if let Statement::Declare { stmts, .. } = statement {
                for query in stmts
                    .iter()
                    .filter_map(|declaration| declaration.for_query.as_deref())
                {
                    let mut cursor = Self::default();
                    let _ = query.visit(&mut cursor);
                    usage.merge(&cursor.finish());
                }
            }
            if matches!(
                statement,
                Statement::Query(_)
                    | Statement::Insert(_)
                    | Statement::Update(_)
                    | Statement::Delete(_)
                    | Statement::Merge(_)
                    | Statement::Copy { .. }
                    | Statement::Truncate(_)
                    | Statement::Lock(_)
            ) {
                usage.merge(&Self::from_statement(statement));
            }
        }
        usage
    }

    pub fn collect_with_routines(statements: &[Statement]) -> Option<Self> {
        let mut usage = Self::collect(statements);
        for statement in statements {
            if let Statement::CreateFunction(function) = statement {
                usage.merge(&details::routine(function)?);
            }
        }
        Some(usage)
    }

    pub fn body_reads(body: &str, procedural: bool) -> Option<Self> {
        let located = if procedural {
            crate::parse::parse_postgres_body_with_function_sources(body)
        } else {
            crate::parse::parse_postgres_sql_with_function_sources(body)
        };
        if !crate::migration::recovery_failures(&located).is_empty() {
            return None;
        }
        let mut usage = Self::default();
        for item in located {
            usage.merge(&Self::from_statement(&item.statement));
        }
        Some(usage)
    }

    fn from_statement(statement: &Statement) -> Self {
        let mut usage = Self::default();
        let _ = statement.visit(&mut usage);
        usage.finish()
    }

    fn finish(mut self) -> Self {
        self.has_wildcard |= !self.bare_columns.is_disjoint(&self.relation_names);
        self.relation_names.clear();
        self.bare_columns.clear();
        self
    }

    pub fn merge(&mut self, other: &Self) {
        self.relations.extend(other.relations.iter().cloned());
        self.columns.extend(other.columns.iter().cloned());
        self.enums.extend(other.enums.iter().cloned());
        self.functions.extend(other.functions.iter().cloned());
        self.positional_writes
            .extend(other.positional_writes.iter().cloned());
        self.writes.extend(other.writes.iter().cloned());
        self.has_wildcard |= other.has_wildcard;
    }

    fn collect_select(&mut self, expr: &SetExpr) {
        match expr {
            SetExpr::Select(select) => {
                self.has_wildcard |= details::wildcards(&select.projection);
                for from in &select.from {
                    details::join_reads(from, &mut self.columns, &mut self.has_wildcard);
                }
            }
            SetExpr::Table(table) => details::read_table(self, table),
            SetExpr::SetOperation { left, right, .. } => {
                self.collect_select(left);
                self.collect_select(right);
            }
            _ => {}
        }
    }

    fn data_type(&mut self, kind: &DataType) {
        self.enums.extend(details::type_reference(kind));
    }
}

#[cfg(test)]
mod tests;
