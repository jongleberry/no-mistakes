use crate::erased_visit::VisitErased;
use sqlparser::ast::{DataType, FunctionReturnType, Query, SetExpr, Statement};
use std::collections::BTreeSet;

mod details;
pub(crate) use details::join_constraint;
pub use details::join_reads;
pub use details::qualified_stars;
mod dml;
mod order;
pub(crate) mod scope;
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
    pub wildcard_relations: BTreeSet<String>,
    skip_table_relation: Option<String>,
    non_column_refs: BTreeSet<usize>,
    scope: scope::Scope,
}

impl SqlCatalogUsage {
    pub fn collect(statements: &[Statement]) -> Self {
        let mut usage = Self::default();
        for statement in statements {
            let mut statement = statement;
            loop {
                match statement {
                    Statement::Explain {
                        statement: inner, ..
                    } => statement = inner,
                    Statement::Prepare {
                        data_types,
                        statement: inner,
                        ..
                    } => {
                        for kind in data_types {
                            usage.data_type(kind);
                        }
                        statement = inner;
                    }
                    _ => break,
                }
            }
            if let Statement::Declare { stmts, .. } = statement {
                for query in stmts
                    .iter()
                    .filter_map(|declaration| declaration.for_query.as_deref())
                {
                    let mut cursor = Self::default();
                    let _ = query.visit_erased(&mut cursor);
                    usage.merge(&cursor);
                }
            }
            let created = match statement {
                Statement::CreateView(view) => Some(view.query.as_ref()),
                Statement::CreateTable(table) => table.query.as_deref(),
                _ => None,
            };
            if let Some(query) = created {
                usage.merge(&Self::collect_query(query));
            }
            if matches!(
                statement,
                Statement::Query(_)
                    | Statement::Insert(_)
                    | Statement::Update(_)
                    | Statement::Delete(_)
                    | Statement::Merge(_)
                    | Statement::Call(_)
                    | Statement::Execute { .. }
                    | Statement::Copy { .. }
                    | Statement::Truncate(_)
                    | Statement::Lock(_)
            ) {
                usage.merge(&Self::from_statement(statement));
            }
        }
        usage
    }

    pub(crate) fn collect_query(query: &Query) -> Self {
        let mut usage = Self::default();
        let _ = query.visit_erased(&mut usage);
        usage
    }

    pub fn collect_with_routines(statements: &[Statement]) -> Option<Self> {
        let mut usage = Self::collect(statements);
        for statement in statements {
            if let Statement::CreateFunction(function) = statement {
                usage.merge(&details::routine(function)?);
                let returned = function.return_type.iter().map(|kind| match kind {
                    FunctionReturnType::DataType(kind) | FunctionReturnType::SetOf(kind) => kind,
                });
                let arguments = function.args.iter().flatten().map(|arg| &arg.data_type);
                for kind in arguments.chain(returned) {
                    usage.data_type(kind);
                }
            }
            if let Statement::CreateProcedure { params, body, .. } = statement {
                for param in params.iter().flatten() {
                    usage.data_type(&param.data_type);
                }
                let _ = params.visit_erased(&mut usage);
                let _ = body.visit_erased(&mut usage);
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
        let _ = statement.visit_erased(&mut usage);
        usage
    }

    pub fn merge(&mut self, other: &Self) {
        self.relations.extend(other.relations.iter().cloned());
        self.columns.extend(other.columns.iter().cloned());
        self.enums.extend(other.enums.iter().cloned());
        self.functions.extend(other.functions.iter().cloned());
        self.positional_writes
            .extend(other.positional_writes.iter().cloned());
        self.writes.extend(other.writes.iter().cloned());
        self.wildcard_relations
            .extend(other.wildcard_relations.iter().cloned());
    }

    fn collect_select(&mut self, expr: &SetExpr) {
        match expr {
            SetExpr::Table(table) => details::read_table(self, table),
            SetExpr::SetOperation { left, right, .. } => {
                self.collect_select(left);
                self.collect_select(right);
            }
            _ => {}
        }
    }

    /// Record calls the policy parser keeps outside the statement AST, such as ON CONFLICT
    /// expressions, with the same name normalization as ordinary calls.
    pub fn record_function_calls(&mut self, calls: &[crate::SqlFunctionCallFact]) {
        for call in calls {
            let parts: Vec<_> = call
                .name_parts
                .iter()
                .map(|part| crate::idents::relation_part_key(part))
                .collect();
            self.functions.insert(parts.join("."));
        }
    }

    fn data_type(&mut self, kind: &DataType) {
        if let DataType::Table(Some(columns)) = kind {
            for column in columns {
                self.data_type(&column.data_type);
            }
        }
        self.enums.extend(details::type_reference(kind));
    }
}

#[cfg(test)]
mod tests;
