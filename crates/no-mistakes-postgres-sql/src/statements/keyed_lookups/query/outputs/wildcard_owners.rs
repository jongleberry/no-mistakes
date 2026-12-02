use crate::idents::object_name_identity;
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArgumentClause, FunctionArguments,
    ObjectName, Query, Select, TableFactor, TableWithJoins,
};
mod bindings;
mod filter;
mod visibility;
use visibility::{LocalScope, SavedInputs};

#[derive(Default)]
pub(in crate::statements::keyed_lookups) struct WildcardOwners {
    local: Vec<LocalScope>,
    saved: Vec<SavedInputs>,
    predicates: Vec<(*const Expr, Vec<LocalScope>)>,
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
            scope.register_chain(chain);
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
            .any(|scope| scope.inputs.qualifiers.contains(qualifier))
    }

    pub(in crate::statements::keyed_lookups) fn contains_column(&self, column: &str) -> bool {
        self.local
            .iter()
            .any(|scope| scope.inputs.columns.contains(column))
    }

    fn has_unknown_columns(&self) -> bool {
        self.local.iter().any(|scope| scope.inputs.unknown_columns)
    }

    pub(in crate::statements::keyed_lookups) fn current_column_exists(
        &self,
        name: &str,
    ) -> Option<bool> {
        self.local.last().map_or(Some(false), |scope| {
            if scope.inputs.columns.contains(name) {
                Some(true)
            } else {
                (!scope.inputs.unknown_columns).then_some(false)
            }
        })
    }

    pub(in crate::statements::keyed_lookups) fn uses_outside_wildcard(
        &self,
        function: &Function,
    ) -> Option<bool> {
        let FunctionArguments::List(list) = &function.args else {
            return None;
        };
        let mut outside = None;
        let mut local_argument = false;
        for arg in &list.args {
            let arg = argument_expr(arg);
            let name = match arg {
                FunctionArgExpr::QualifiedWildcard(name)
                | FunctionArgExpr::Expr(Expr::QualifiedWildcard(name, _)) => name,
                FunctionArgExpr::Expr(expr) => {
                    local_argument |= filter::uses_local_row(expr, self);
                    continue;
                }
                _ => continue,
            };
            let qualifier = local_relation_key(name);
            if self.contains(&qualifier) {
                return Some(false);
            }
            outside = Some(true);
        }
        if outside.is_some()
            && (local_argument
                || function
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

fn argument_expr(arg: &FunctionArg) -> &FunctionArgExpr {
    match arg {
        FunctionArg::Unnamed(arg)
        | FunctionArg::Named { arg, .. }
        | FunctionArg::ExprNamed { arg, .. } => arg,
    }
}

pub(in crate::statements::keyed_lookups) fn function_wildcards(
    function: &Function,
) -> impl Iterator<Item = &ObjectName> {
    let args = match &function.args {
        FunctionArguments::List(list) => list.args.as_slice(),
        _ => &[],
    };
    argument_wildcards(args)
}

pub(in crate::statements::keyed_lookups) fn factor_wildcards(
    factor: &TableFactor,
) -> impl Iterator<Item = &ObjectName> {
    let args = match factor {
        TableFactor::Function { args, .. } => args.as_slice(),
        TableFactor::Table {
            args: Some(args), ..
        } => args.args.as_slice(),
        _ => &[],
    };
    argument_wildcards(args)
}

fn argument_wildcards(args: &[FunctionArg]) -> impl Iterator<Item = &ObjectName> {
    args.iter().filter_map(|arg| match argument_expr(arg) {
        FunctionArgExpr::QualifiedWildcard(name) => Some(name),
        _ => None,
    })
}

// PostgreSQL only accepts database qualification for the current database.
pub(in crate::statements::keyed_lookups) fn local_relation_key(name: &ObjectName) -> String {
    if name.0.len() == 3 {
        object_name_identity(&ObjectName(name.0[1..].to_vec()))
    } else {
        object_name_identity(name)
    }
}
