use super::{details, scope::Bindings, SqlCatalogUsage};
use crate::idents::{ident_key, object_name_identity, relation_part_key};
use sqlparser::ast::{
    Expr, FunctionArg, FunctionArgOperator, FunctionArguments, ObjectName, Query, Select,
    SelectItem, SelectItemQualifiedWildcardKind, Statement, TableFactor, Visitor,
};
use std::{collections::BTreeSet, ops::ControlFlow};

impl SqlCatalogUsage {
    pub(super) fn project(&mut self, items: &[SelectItem], star: &BTreeSet<String>) {
        for item in items {
            match item {
                SelectItem::Wildcard(_) => self.wildcard_relations.extend(star.iter().cloned()),
                SelectItem::QualifiedWildcard(
                    SelectItemQualifiedWildcardKind::ObjectName(name),
                    _,
                ) => {
                    self.mark_whole_row(&object_name_identity(name));
                }
                _ => {}
            }
        }
    }

    fn mark_whole_row(&mut self, qualifier: &str) {
        self.wildcard_relations
            .extend(self.scope.lookup(qualifier).cloned());
    }

    fn skip_argument_labels(&mut self, args: &[FunctionArg]) {
        for arg in args {
            if let FunctionArg::ExprNamed {
                name,
                operator: FunctionArgOperator::RightArrow | FunctionArgOperator::Assignment,
                ..
            } = arg
            {
                self.non_column_refs.insert(std::ptr::from_ref(name).addr());
            }
        }
    }

    fn mark_wildcard_arguments(&mut self, args: &[sqlparser::ast::FunctionArg]) {
        for name in details::qualified_stars(args) {
            self.mark_whole_row(&object_name_identity(name));
        }
    }
}

impl Visitor for SqlCatalogUsage {
    type Break = ();

    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<()> {
        details::collect_writes(self, statement);
        if let Statement::Call(function) = statement {
            self.functions.insert(object_name_identity(&function.name));
        }
        self.enter_statement(statement);
        ControlFlow::Continue(())
    }

    fn post_visit_statement(&mut self, _: &Statement) -> ControlFlow<()> {
        self.scope.bindings.pop();
        ControlFlow::Continue(())
    }

    fn pre_visit_relation(&mut self, name: &ObjectName) -> ControlFlow<()> {
        let identity = object_name_identity(name);
        if self.skip_table_relation.take().as_ref() != Some(&identity) {
            self.relations.insert(identity);
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        match factor {
            TableFactor::Function { name, args, .. } => {
                self.functions.insert(object_name_identity(name));
                self.skip_argument_labels(args);
                self.mark_wildcard_arguments(args);
            }
            TableFactor::Table {
                name,
                args: Some(args),
                ..
            } => {
                let identity = object_name_identity(name);
                self.skip_table_relation = Some(identity.clone());
                self.functions.insert(identity);
                self.skip_argument_labels(&args.args);
                self.mark_wildcard_arguments(&args.args);
            }
            TableFactor::Table { name, .. } if self.scope.is_cte(name) => {
                self.skip_table_relation = Some(object_name_identity(name));
            }
            _ => {}
        }
        if let TableFactor::Table { alias, .. }
        | TableFactor::Function { alias, .. }
        | TableFactor::TableFunction { alias, .. }
        | TableFactor::Derived { alias, .. } = factor
        {
            for column in alias.iter().flat_map(|alias| &alias.columns) {
                if let Some(data_type) = &column.data_type {
                    self.data_type(data_type);
                }
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.scope.enter_query(query);
        self.collect_select(&query.body);
        self.skip_output_aliases(query);
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.scope.leave_query();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        let mut bindings = Bindings::default();
        for from in &select.from {
            bindings.joined(from, &self.scope, &mut self.wildcard_relations);
            details::join_reads(from, &mut self.columns);
        }
        let star = bindings.tables.clone();
        self.scope.bindings.push(bindings);
        self.project(&select.projection, &star);
        self.skip_distinct_aliases(select);
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.scope.leave_select(select);
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        match expr {
            Expr::Identifier(_)
                if self
                    .non_column_refs
                    .contains(&std::ptr::from_ref(expr).addr()) => {}
            Expr::Identifier(name) => {
                let name = ident_key(name);
                self.mark_whole_row(&relation_part_key(&name));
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
                    self.skip_argument_labels(&args.args);
                    self.mark_wildcard_arguments(&args.args);
                }
            }
            Expr::QualifiedWildcard(name, _) => self.mark_whole_row(&object_name_identity(name)),
            Expr::Cast { data_type, .. } => self.data_type(data_type),
            Expr::TypedString(value) => self.data_type(&value.data_type),
            _ => {}
        }
        ControlFlow::Continue(())
    }
}
