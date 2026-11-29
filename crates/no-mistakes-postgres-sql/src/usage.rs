use crate::idents::{ident_key, object_name_identity};
use sqlparser::ast::{
    DataType, Expr, ObjectName, Query, SelectItem, SetExpr, Statement, TableFactor, Visit, Visitor,
};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

/// Conservative catalog references projected from a prepared SQL program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SqlCatalogUsage {
    pub relations: BTreeSet<String>,
    pub columns: BTreeSet<String>,
    pub enums: BTreeSet<String>,
    pub functions: BTreeSet<String>,
    pub writes: BTreeSet<(String, String)>,
    pub has_wildcard: bool,
    relation_names: BTreeSet<String>,
}

impl SqlCatalogUsage {
    pub fn collect(statements: &[Statement]) -> Self {
        let mut usage = Self::default();
        for statement in statements {
            if matches!(
                statement,
                Statement::Query(_)
                    | Statement::Insert(_)
                    | Statement::Update(_)
                    | Statement::Delete(_)
                    | Statement::Merge(_)
            ) {
                let _ = statement.visit(&mut usage);
                let mut writes = Vec::new();
                crate::statements::writes::collect(statement, &mut writes);
                for write in writes {
                    usage.relations.insert(write.table.clone());
                    if let Some(columns) = write.column_keys {
                        usage.writes.extend(
                            columns
                                .into_iter()
                                .map(|column| (write.table.clone(), column)),
                        );
                    }
                }
            }
        }
        usage.finish()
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
            let _ = item.statement.visit(&mut usage);
        }
        Some(usage.finish())
    }

    fn finish(mut self) -> Self {
        self.has_wildcard |= !self.columns.is_disjoint(&self.relation_names);
        self.relation_names.clear();
        self
    }

    pub fn merge(&mut self, other: &Self) {
        self.relations.extend(other.relations.iter().cloned());
        self.columns.extend(other.columns.iter().cloned());
        self.enums.extend(other.enums.iter().cloned());
        self.functions.extend(other.functions.iter().cloned());
        self.writes.extend(other.writes.iter().cloned());
        self.has_wildcard |= other.has_wildcard;
    }

    fn data_type(&mut self, kind: &DataType) {
        if let DataType::Custom(name, _) = kind {
            self.enums.insert(object_name_identity(name));
        }
    }
}

impl Visitor for SqlCatalogUsage {
    type Break = ();

    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<()> {
        let returning = match statement {
            Statement::Insert(value) => &value.returning,
            Statement::Update(value) => &value.returning,
            Statement::Delete(value) => &value.returning,
            _ => return ControlFlow::Continue(()),
        };
        self.has_wildcard |= returning.as_deref().is_some_and(wildcards);
        ControlFlow::Continue(())
    }

    fn pre_visit_relation(&mut self, name: &ObjectName) -> ControlFlow<()> {
        self.relations.insert(object_name_identity(name));
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        if let TableFactor::Table { name, alias, .. } = factor {
            let qualifier = alias
                .as_ref()
                .map(|alias| &alias.name)
                .or_else(|| name.0.last()?.as_ident());
            if let Some(qualifier) = qualifier {
                self.relation_names.insert(ident_key(qualifier));
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.has_wildcard |= queries_have_wildcards(&query.body);
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        match expr {
            Expr::Identifier(name) => {
                self.columns.insert(ident_key(name));
            }
            Expr::CompoundIdentifier(names) => {
                if let Some(name) = names.last() {
                    self.columns.insert(ident_key(name));
                }
            }
            Expr::Function(function) => {
                self.functions.insert(object_name_identity(&function.name));
            }
            Expr::Cast { data_type, .. } => self.data_type(data_type),
            Expr::TypedString(value) => self.data_type(&value.data_type),
            _ => {}
        }
        ControlFlow::Continue(())
    }
}

fn queries_have_wildcards(expr: &SetExpr) -> bool {
    match expr {
        SetExpr::Select(select) => wildcards(&select.projection),
        SetExpr::SetOperation { left, right, .. } => {
            queries_have_wildcards(left) || queries_have_wildcards(right)
        }
        _ => false,
    }
}

fn wildcards(items: &[SelectItem]) -> bool {
    items.iter().any(|item| {
        matches!(
            item,
            SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(_, _)
        )
    })
}
