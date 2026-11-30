use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::{ident_key, object_name_identity, relation_part_key};
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArgumentClause, FunctionArguments,
    JoinConstraint, ObjectName, Query, Select, TableFactor, TableWithJoins,
};
mod filter;
mod visibility;
use visibility::{LocalScope, SavedInputs};

#[derive(Default)]
pub(in crate::statements::keyed_lookups) struct WildcardOwners {
    local: Vec<LocalScope>,
    saved: Vec<SavedInputs>,
    queries: Vec<QueryScope>,
}

struct QueryScope {
    direct_select: Option<*const Select>,
    retained: bool,
    depth: usize,
}

impl WildcardOwners {
    pub(in crate::statements::keyed_lookups) fn enter_query(&mut self, query: &Query) {
        self.queries.push(QueryScope {
            direct_select: query.body.as_select().map(std::ptr::from_ref),
            retained: false,
            depth: self.local.len(),
        });
    }

    pub(in crate::statements::keyed_lookups) fn leave_query(&mut self) {
        if self.queries.pop().is_some_and(|scope| scope.retained) {
            self.leave_scope();
        }
    }

    pub(in crate::statements::keyed_lookups) fn in_query(&self) -> bool {
        !self.queries.is_empty()
    }

    pub(in crate::statements::keyed_lookups) fn enter_select(&mut self, select: &Select) {
        self.enter_chains(&select.from);
    }

    pub(in crate::statements::keyed_lookups) fn leave_select(&mut self, select: &Select) {
        if let Some(scope) = self
            .queries
            .last_mut()
            .filter(|scope| scope.direct_select == Some(std::ptr::from_ref(select)))
        {
            scope.retained = true;
        } else {
            self.leave_scope();
        }
    }

    fn enter_chains(&mut self, chains: &[TableWithJoins]) {
        let mut scope = LocalScope {
            has_inputs: !chains.is_empty(),
            ..LocalScope::default()
        };
        for chain in chains {
            register_chain(chain, &mut scope.names, &mut scope.prefixes);
        }
        self.local.push(scope);
    }

    fn leave_scope(&mut self) {
        self.local.pop();
    }

    pub(in crate::statements::keyed_lookups) fn has_inputs(&self) -> bool {
        self.local.iter().any(|scope| scope.has_inputs)
    }

    pub(in crate::statements::keyed_lookups) fn contains(&self, qualifier: &str) -> bool {
        self.local
            .iter()
            .rev()
            .any(|scope| scope.names.contains(qualifier))
    }

    pub(in crate::statements::keyed_lookups) fn uses_outside_wildcard(
        &self,
        function: &Function,
    ) -> Option<bool> {
        let FunctionArguments::List(list) = &function.args else {
            return None;
        };
        let mut outside = None;
        for arg in &list.args {
            let arg = match arg {
                FunctionArg::Unnamed(arg)
                | FunctionArg::Named { arg, .. }
                | FunctionArg::ExprNamed { arg, .. } => arg,
            };
            let name = match arg {
                FunctionArgExpr::QualifiedWildcard(name)
                | FunctionArgExpr::Expr(Expr::QualifiedWildcard(name, _)) => name,
                _ => continue,
            };
            let qualifier = local_relation_key(name);
            if self.contains(&qualifier) {
                return Some(false);
            }
            outside = Some(true);
        }
        if outside.is_some()
            && (function
                .filter
                .as_deref()
                .is_some_and(|condition| filter::uses_local_row(condition, self))
                || list.clauses.iter().any(|clause| match clause {
                    FunctionArgumentClause::OrderBy(ordering) => ordering
                        .iter()
                        .any(|item| filter::uses_local_row(&item.expr, self)),
                    _ => false,
                }))
        {
            return Some(false);
        }
        outside
    }
}

fn register_chain(
    chain: &TableWithJoins,
    local: &mut FxHashSet<String>,
    prefixes: &mut FxHashMap<*const TableFactor, FxHashSet<String>>,
) {
    register_factor(&chain.relation, local, prefixes);
    for join in &chain.joins {
        register_factor(&join.relation, local, prefixes);
        if let Some(JoinConstraint::UsingAlias(_, alias)) =
            super::super::super::join::join_constraint(&join.join_operator)
        {
            local.insert(relation_part_key(&ident_key(alias)));
        }
    }
}

fn register_factor(
    factor: &TableFactor,
    local: &mut FxHashSet<String>,
    prefixes: &mut FxHashMap<*const TableFactor, FxHashSet<String>>,
) {
    if matches!(
        factor,
        TableFactor::Derived { lateral: true, .. }
            | TableFactor::NestedJoin { alias: Some(_), .. }
            | TableFactor::Table { args: Some(_), .. }
            | TableFactor::TableFunction { .. }
            | TableFactor::Function { .. }
            | TableFactor::UNNEST { .. }
    ) {
        prefixes.insert(std::ptr::from_ref(factor), local.clone());
    }
    match factor {
        TableFactor::NestedJoin {
            table_with_joins,
            alias: None,
            ..
        } => {
            register_chain(table_with_joins, local, prefixes);
            return;
        }
        TableFactor::Table {
            name, alias: None, ..
        }
        | TableFactor::Function {
            name, alias: None, ..
        } => {
            local.insert(local_relation_key(name));
            if let Some(ident) = name.0.last().and_then(|part| part.as_ident()) {
                local.insert(relation_part_key(&ident_key(ident)));
            }
            return;
        }
        _ => {}
    }
    if let Some(qualifier) = super::super::super::table::factor_qualifier(factor) {
        local.insert(relation_part_key(&qualifier));
    }
}

// PostgreSQL only accepts database qualification for the current database.
pub(in crate::statements::keyed_lookups) fn local_relation_key(name: &ObjectName) -> String {
    if name.0.len() == 3 {
        object_name_identity(&ObjectName(name.0[1..].to_vec()))
    } else {
        object_name_identity(name)
    }
}
