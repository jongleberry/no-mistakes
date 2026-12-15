use super::{CteUses, Demand};
use crate::erased_visit::VisitErased;
use crate::idents::{ident_key, object_name_identity, relation_part_key, relation_suffix_key};
use crate::star_projection::{
    classify_qualified_wildcard, keeps_narrowing, QualifiedWildcardTarget,
};
use sqlparser::ast::{
    OrderByExpr, Query, Select, SelectItem, SetExpr, TableFactor, TableWithJoins,
};

impl Demand {
    /// Check width when assigning demand to a query root. Parenthesized arms
    /// inherit that demand when the traversal reaches them.
    pub(super) fn for_query(self, query: &Query) -> Self {
        let mut body = query.body.as_ref();
        while let SetExpr::Query(query) = body {
            body = &query.body;
        }
        match body {
            SetExpr::SetOperation { left, right, .. }
                if has_fixed_width_arm(left) || has_fixed_width_arm(right) =>
            {
                Self::Whole
            }
            _ => self,
        }
    }
}

fn has_fixed_width_arm(body: &SetExpr) -> bool {
    match body {
        SetExpr::Select(select) => !select
            .projection
            .iter()
            .any(|item| is_variable_width_item(select, item)),
        SetExpr::Query(query) => has_fixed_width_arm(&query.body),
        SetExpr::SetOperation { left, right, .. } => {
            has_fixed_width_arm(left) || has_fixed_width_arm(right)
        }
        SetExpr::Table(_) => false,
        _ => true,
    }
}

fn is_variable_width_item(select: &Select, item: &SelectItem) -> bool {
    match item {
        SelectItem::Wildcard(_) => true,
        SelectItem::QualifiedWildcard(kind, _) => match classify_qualified_wildcard(kind) {
            QualifiedWildcardTarget::ObjectName(_) => true,
            QualifiedWildcardTarget::ParenthesizedIdent(ident) => {
                matches_visible_from(&select.from, &relation_part_key(&ident_key(ident)))
            }
            QualifiedWildcardTarget::FixedRow(_)
            | QualifiedWildcardTarget::StaticCast { .. }
            | QualifiedWildcardTarget::OtherExpr(_) => false,
        },
        _ => false,
    }
}

fn matches_visible_from(from: &[TableWithJoins], key: &str) -> bool {
    fn factor_matches(factor: &TableFactor, key: &str) -> bool {
        match factor {
            TableFactor::Table { name, alias, .. } => {
                if let Some(alias) = alias {
                    return relation_part_key(&ident_key(&alias.name)) == key;
                }
                let table = object_name_identity(name);
                table == key || relation_suffix_key(&table) == key
            }
            TableFactor::Derived { alias, .. }
            | TableFactor::Function { alias, .. }
            | TableFactor::TableFunction { alias, .. }
            | TableFactor::UNNEST { alias, .. }
            | TableFactor::JsonTable { alias, .. }
            | TableFactor::XmlTable { alias, .. }
            | TableFactor::OpenJsonTable { alias, .. } => alias
                .as_ref()
                .is_some_and(|a| relation_part_key(&ident_key(&a.name)) == key),
            TableFactor::NestedJoin {
                table_with_joins,
                alias,
            } => {
                alias
                    .as_ref()
                    .is_some_and(|a| relation_part_key(&ident_key(&a.name)) == key)
                    || factor_matches(&table_with_joins.relation, key)
                    || table_with_joins
                        .joins
                        .iter()
                        .any(|j| factor_matches(&j.relation, key))
            }
            _ => false,
        }
    }
    from.iter().any(|t| {
        factor_matches(&t.relation, key) || t.joins.iter().any(|j| factor_matches(&j.relation, key))
    })
}

impl CteUses {
    pub(super) fn record_order(&mut self, body: &SetExpr, order: &[OrderByExpr]) {
        if !order.is_empty() {
            let mut body = body;
            while let SetExpr::Query(query) = body {
                body = &query.body;
            }
            if let SetExpr::Select(select) = body {
                let rows = self.orders.entry(select.as_ref()).or_default();
                for expression in order {
                    let _ = expression.visit_erased(rows);
                }
            }
        }
    }

    pub(super) fn visit_body(&mut self, body: &SetExpr, demand: Demand) {
        match body {
            SetExpr::Select(select) => {
                self.select_demands.insert(select.as_ref(), demand);
            }
            SetExpr::Query(query) => {
                self.query_demands.insert(query.as_ref(), demand);
            }
            SetExpr::SetOperation {
                op,
                set_quantifier,
                left,
                right,
            } => {
                let demand = if keeps_narrowing(op, set_quantifier) {
                    demand
                } else {
                    Demand::Whole
                };
                self.visit_body(left, demand);
                self.visit_body(right, demand);
            }
            _ => {}
        }
    }
    pub(super) fn count_table_arms(&mut self, body: &SetExpr) {
        match body {
            SetExpr::Table(table) if table.schema_name.is_none() => {
                if let Some(id) = table
                    .table_name
                    .as_ref()
                    .and_then(|name| self.scope.lookup(&ident_key(name)))
                {
                    self.record(id, Demand::Whole);
                }
            }
            SetExpr::SetOperation { left, right, .. } => {
                self.count_table_arms(left);
                self.count_table_arms(right);
            }
            _ => {}
        }
    }
}
