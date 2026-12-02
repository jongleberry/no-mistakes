use super::{ident_key, object_name_identity, Audit, Scope};
use sqlparser::ast::{Expr, TableFactor};

pub(super) struct ActiveJoin {
    factor: *const TableFactor,
    parent: Scope,
    nested: bool,
}

pub(super) struct HiddenDerivedInputs {
    factor: *const TableFactor,
    scopes: Vec<Scope>,
}

impl Audit {
    pub(super) fn enter_join(&mut self, factor: &TableFactor) {
        if matches!(factor, TableFactor::Derived { lateral: false, .. }) {
            let depth = self.queries.last().map_or_else(
                || self.selects.len().saturating_sub(1),
                |query| query.scope_depth,
            );
            self.hidden_derived_inputs.push(HiddenDerivedInputs {
                factor: std::ptr::from_ref(factor),
                scopes: self.selects.split_off(depth),
            });
            return;
        }
        let Some(parent) = self.selects.last_mut() else {
            return;
        };
        let factor = std::ptr::from_ref(factor);
        let Some(prefix) = parent.preceding.remove(&factor) else {
            return;
        };
        let inner = parent.nested_joins.remove(&factor);
        let previous = std::mem::replace(parent, prefix);
        self.active_joins.push(ActiveJoin {
            factor,
            parent: previous,
            nested: inner.is_some(),
        });
        if let Some(inner) = inner {
            self.selects.push(inner);
        }
    }

    pub(super) fn leave_join(&mut self, factor: &TableFactor) {
        if let Some(hidden) = self
            .hidden_derived_inputs
            .pop_if(|hidden| std::ptr::eq(hidden.factor, factor))
        {
            self.selects.extend(hidden.scopes);
            return;
        }
        if let Some(active) = self
            .active_joins
            .pop_if(|active| std::ptr::eq(active.factor, factor))
        {
            if active.nested {
                self.finish_select();
            }
            self.finish_select();
            self.selects.push(active.parent);
        }
    }
}

pub(super) struct ActivePredicate {
    expression: *const Expr,
    scopes: Vec<Scope>,
}

impl Audit {
    pub(super) fn enter_predicate(&mut self, expression: &Expr) {
        let Some(parent) = self.selects.last_mut() else {
            return;
        };
        let expression = std::ptr::from_ref(expression);
        let Some(prefix) = parent.predicates.remove(&expression) else {
            return;
        };
        let depth = self.queries.last().map_or_else(
            || self.selects.len().saturating_sub(1),
            |query| query.scope_depth,
        );
        let scopes = self.selects.split_off(depth);
        self.active_predicates
            .push(ActivePredicate { expression, scopes });
        self.selects.push(prefix);
    }

    pub(super) fn leave_predicate(&mut self, expression: &Expr) {
        if let Some(active) = self
            .active_predicates
            .pop_if(|active| std::ptr::eq(active.expression, expression))
        {
            self.finish_select();
            self.selects.extend(active.scopes);
        }
    }
}

impl Audit {
    pub(super) fn inspect_expr(&mut self, expr: &Expr) {
        let ptr = std::ptr::from_ref(expr);
        if self.id_refs.remove(&ptr) || self.row_refs.remove(&ptr) {
            return;
        }
        match expr {
            Expr::Subquery(query) => {
                self.scalar_queries
                    .insert(std::ptr::from_ref(query.as_ref()));
            }
            Expr::Function(function) => self.inspect_function(ptr, function),
            Expr::CompoundIdentifier(parts) if parts.len() >= 2 => {
                self.inspect_qualified_identifier(parts);
            }
            Expr::CompoundFieldAccess { access_chain, .. } => {
                self.row_refs
                    .extend(access_chain.iter().filter_map(|access| match access {
                        sqlparser::ast::AccessExpr::Dot(name @ Expr::Identifier(_)) => {
                            Some(std::ptr::from_ref(name))
                        }
                        _ => None,
                    }));
            }
            Expr::QualifiedWildcard(name, _) => self.disallow_wildcard(&object_name_identity(name)),
            Expr::Identifier(name) => self.inspect_bare_identifier(&ident_key(name), ptr),
            _ => {}
        }
    }
}
