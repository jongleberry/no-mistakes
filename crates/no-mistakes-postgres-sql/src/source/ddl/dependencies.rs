//! CTE output names become visible according to PostgreSQL definition order.
use super::super::{
    expressions, locations::Locations, PostgresSqlFunctionReference, PostgresSqlName,
};
use crate::erased_visit::VisitErased;
use crate::idents::ident_key;
use crate::schema_state::call_arguments::{known_argument_types, known_signature};
use crate::statements::TableTokenIndex;
use sqlparser::ast::{
    Expr, ObjectName, Query, Spanned, Statement, TableFactor, TableObject, Visitor,
};
use sqlparser::tokenizer::Span;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::ControlFlow,
};

mod facts;
mod table_arms;
pub(crate) use facts::{DdlDependencies, DdlFunctionReference};

struct Scope {
    bindings: BTreeSet<String>,
    definitions: BTreeMap<usize, String>,
}

pub(super) fn collect(
    node: &impl VisitErased,
    tokens: &TableTokenIndex,
    locations: Option<&Locations<'_>>,
    columns: Option<&BTreeMap<String, String>>,
) -> DdlDependencies {
    struct Dependencies<'a, 's> {
        locations: Option<&'a Locations<'s>>,
        functions: Vec<DdlFunctionReference>,
        columns: Option<&'a BTreeMap<String, String>>,
        tokens: &'a TableTokenIndex,
        complete: bool,
        scopes: Vec<Scope>,
        relations: BTreeMap<Vec<String>, PostgresSqlName>,
        function_relations: BTreeSet<*const ObjectName>,
    }
    impl Visitor for Dependencies<'_, '_> {
        type Break = ();
        fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<()> {
            if let Statement::Insert(insert) = statement {
                if let TableObject::TableName(name) = &insert.table {
                    let fact = expressions::name(name);
                    self.relations
                        .entry(relation_name_key(&fact))
                        .or_insert(fact);
                }
            }
            ControlFlow::Continue(())
        }

        fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
            // Inherited bindings stay borrowed through ancestor scopes.
            let mut bindings = BTreeSet::new();
            let definitions: BTreeMap<_, _> = query
                .with
                .iter()
                .flat_map(|with| &with.cte_tables)
                .map(|cte| {
                    (
                        cte.query.as_ref() as *const Query as usize,
                        ident_key(&cte.alias.name),
                    )
                })
                .collect();
            if query.with.as_ref().is_some_and(|with| with.recursive) {
                bindings.extend(definitions.values().cloned());
            }
            self.scopes.push(Scope {
                bindings,
                definitions,
            });
            ControlFlow::Continue(())
        }
        fn post_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
            let mut tables = Vec::new();
            table_arms::collect(&query.body, &mut tables);
            for table in tables {
                if let Some(name) = self.tokens.unique_name(table) {
                    self.relation(expressions::name(&name));
                } else {
                    self.complete = false;
                }
            }
            self.scopes.pop();
            if let Some(parent) = self.scopes.last_mut() {
                if let Some(name) = parent.definitions.get(&(query as *const Query as usize)) {
                    parent.bindings.insert(name.clone());
                }
            }
            ControlFlow::Continue(())
        }
        fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
            if let Expr::Function(function) = expr {
                let no_parameters = BTreeMap::new();
                let signature = self.columns.and_then(|columns| {
                    let columns = if self.scopes.is_empty() {
                        columns
                    } else {
                        &no_parameters
                    };
                    known_signature(function, columns)
                });
                self.function(&function.name, expr.span(), signature);
            }
            ControlFlow::Continue(())
        }
        fn pre_visit_relation(&mut self, name: &ObjectName) -> ControlFlow<()> {
            if self.scopes.is_empty() && !self.function_relations.remove(&std::ptr::from_ref(name))
            {
                self.relation(expressions::name(name));
            }
            ControlFlow::Continue(())
        }

        fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
            match factor {
                TableFactor::Table {
                    name, args: None, ..
                } => {
                    self.relation(expressions::name(name));
                }
                TableFactor::Table {
                    name,
                    args: Some(args),
                    ..
                } => {
                    if self.scopes.is_empty() {
                        self.function_relations.insert(std::ptr::from_ref(name));
                    }
                    self.table_function(name, &args.args);
                }
                TableFactor::Function { name, args, .. } => self.table_function(name, args),
                _ => (),
            }
            ControlFlow::Continue(())
        }
    }
    impl Dependencies<'_, '_> {
        fn table_function(&mut self, name: &ObjectName, args: &[sqlparser::ast::FunctionArg]) {
            let signature = self
                .columns
                .and_then(|_| known_argument_types(args, &BTreeMap::new()));
            self.function(name, name.span(), signature);
        }

        fn function(&mut self, name: &ObjectName, span: Span, argument_types: Option<Vec<String>>) {
            self.functions.push(DdlFunctionReference {
                reference: PostgresSqlFunctionReference {
                    name: expressions::name(name),
                    span: self.locations.and_then(|locations| locations.span(span)),
                },
                argument_types,
            });
        }

        fn relation(&mut self, fact: PostgresSqlName) {
            let key = relation_name_key(&fact);
            let cte = key.len() == 1
                && self
                    .scopes
                    .iter()
                    .rev()
                    .any(|scope| scope.bindings.contains(&key[0]));
            if !cte {
                self.relations.entry(key).or_insert(fact);
            }
        }
    }
    let mut dependencies = Dependencies {
        locations,
        columns,
        functions: Vec::new(),
        tokens,
        complete: true,
        scopes: Vec::new(),
        relations: BTreeMap::new(),
        function_relations: BTreeSet::new(),
    };
    let _ = node.visit_erased(&mut dependencies);
    facts::sort_calls(&mut dependencies.functions);
    DdlDependencies {
        relations: dependencies.relations.into_values().collect(),
        complete: dependencies.complete,
        functions: dependencies.functions,
    }
}

fn relation_name_key(fact: &PostgresSqlName) -> Vec<String> {
    fact.parts
        .iter()
        .map(|part| part.identity.clone())
        .collect()
}
