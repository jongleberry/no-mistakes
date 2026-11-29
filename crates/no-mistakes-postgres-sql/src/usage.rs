use crate::idents::{ident_key, object_name_identity};
use sqlparser::ast::{
    DataType, Expr, FunctionArguments, ObjectName, OutputClause, Query, SetExpr, Statement,
    TableFactor, Visit, Visitor,
};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

mod details;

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
    bare_columns: BTreeSet<String>,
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

impl Visitor for SqlCatalogUsage {
    type Break = ();

    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<()> {
        details::collect_writes(self, statement);
        let returning = match statement {
            Statement::Insert(value) => {
                self.relation_names.extend(details::insert_qualifier(value));
                value.returning.as_deref()
            }
            Statement::Update(value) => value.returning.as_deref(),
            Statement::Delete(value) => value.returning.as_deref(),
            Statement::Merge(value) => match &value.output {
                Some(OutputClause::Returning { select_items, .. }) => Some(select_items.as_slice()),
                _ => None,
            },
            _ => None,
        };
        self.has_wildcard |= returning.is_some_and(details::wildcards);
        ControlFlow::Continue(())
    }

    fn pre_visit_relation(&mut self, name: &ObjectName) -> ControlFlow<()> {
        self.relations.insert(object_name_identity(name));
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        if let TableFactor::Function { name, args, .. } = factor {
            self.functions.insert(object_name_identity(name));
            self.has_wildcard |= details::has_qualified_star(args);
        }
        if let TableFactor::Table {
            name, alias, args, ..
        } = factor
        {
            if let Some(args) = args {
                self.functions.insert(object_name_identity(name));
                self.has_wildcard |= details::has_qualified_star(&args.args);
            }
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
        self.collect_select(&query.body);
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        match expr {
            Expr::Identifier(name) => {
                let name = ident_key(name);
                self.bare_columns.insert(name.clone());
                self.columns.insert(name);
            }
            Expr::CompoundIdentifier(names) => {
                if let Some(name) = names.last() {
                    self.columns.insert(ident_key(name));
                }
            }
            Expr::Function(function) => {
                self.functions.insert(object_name_identity(&function.name));
                if let FunctionArguments::List(args) = &function.args {
                    self.has_wildcard |= details::has_qualified_star(&args.args);
                }
            }
            Expr::Cast { data_type, .. } => self.data_type(data_type),
            Expr::TypedString(value) => self.data_type(&value.data_type),
            _ => {}
        }
        ControlFlow::Continue(())
    }
}
