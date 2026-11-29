use crate::fx::FxHashSet;
use crate::idents::{ident_key, object_name_identity, relation_part_key};
use sqlparser::ast::{
    Function, FunctionArg, FunctionArgExpr, FunctionArguments, JoinConstraint, ObjectName, Select,
    TableFactor, TableWithJoins,
};

#[derive(Default)]
pub(super) struct WildcardOwners {
    local: Vec<FxHashSet<String>>,
}

impl WildcardOwners {
    pub(super) fn enter_select(&mut self, select: &Select) {
        self.enter_chains(&select.from);
    }

    pub(super) fn enter_chains(&mut self, chains: &[TableWithJoins]) {
        let mut qualifiers = FxHashSet::default();
        for chain in chains {
            register_chain(chain, &mut qualifiers);
        }
        self.local.push(qualifiers);
    }

    pub(super) fn leave_scope(&mut self) {
        self.local.pop();
    }

    pub(super) fn function_may_use_outside_row(&self, function: &Function) -> bool {
        let FunctionArguments::List(list) = &function.args else {
            return false;
        };
        list.args.iter().any(|arg| {
            let arg = match arg {
                FunctionArg::Unnamed(arg)
                | FunctionArg::Named { arg, .. }
                | FunctionArg::ExprNamed { arg, .. } => arg,
            };
            let FunctionArgExpr::QualifiedWildcard(name) = arg else {
                return false;
            };
            let qualifier = local_relation_key(name);
            !self
                .local
                .iter()
                .rev()
                .any(|scope| scope.contains(&qualifier))
        })
    }
}

fn register_chain(chain: &TableWithJoins, local: &mut FxHashSet<String>) {
    register_factor(&chain.relation, local);
    for join in &chain.joins {
        register_factor(&join.relation, local);
        if let Some(JoinConstraint::UsingAlias(_, alias)) =
            super::super::super::join::join_constraint(&join.join_operator)
        {
            local.insert(relation_part_key(&ident_key(alias)));
        }
    }
}

fn register_factor(factor: &TableFactor, local: &mut FxHashSet<String>) {
    match factor {
        TableFactor::NestedJoin {
            table_with_joins,
            alias: None,
            ..
        } => {
            register_chain(table_with_joins, local);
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
fn local_relation_key(name: &ObjectName) -> String {
    if name.0.len() == 3 {
        object_name_identity(&ObjectName(name.0[1..].to_vec()))
    } else {
        object_name_identity(name)
    }
}
