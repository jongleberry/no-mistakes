use super::{details, SqlCatalogUsage};
use crate::idents::{ident_key, object_name_identity};
use sqlparser::ast::{
    Expr, FunctionArguments, ObjectName, OutputClause, Query, Statement, TableFactor, Visitor,
};
use std::ops::ControlFlow;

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
        let identity = object_name_identity(name);
        if self.skip_function_relation.take().as_ref() != Some(&identity) {
            self.relations.insert(identity);
        }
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
                let identity = object_name_identity(name);
                self.skip_function_relation = Some(identity.clone());
                self.functions.insert(identity);
                self.has_wildcard |= details::has_qualified_star(&args.args);
                return ControlFlow::Continue(());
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
