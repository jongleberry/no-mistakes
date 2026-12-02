use crate::fx::FxHashMap;
use crate::idents::{ident_key, object_name_ident};
use crate::output_label::implicit_output_label;
use sqlparser::ast::{
    JoinConstraint, JoinOperator, Select, SelectItem, SetExpr, TableFactor, TableWithJoins, Values,
};

mod order;
pub(super) mod wildcard;
pub(super) use order::QueryOrder;

#[derive(Default)]
pub(super) struct FromScope {
    bindings: Vec<Binding>,
    source_limits: FxHashMap<*const TableFactor, usize>,
    pub(super) visible: usize,
    pub(super) join_group: bool,
}

struct Binding {
    alias: Option<String>,
    columns: Option<Vec<String>>,
}

impl FromScope {
    pub(super) fn new(select: &Select) -> Self {
        Self::for_joins(&select.from, false)
    }

    pub(super) fn named_group(factor: &TableFactor) -> Option<Self> {
        let TableFactor::NestedJoin {
            table_with_joins,
            alias: Some(_),
        } = factor
        else {
            return None;
        };
        Some(Self::for_joins(
            std::slice::from_ref(table_with_joins),
            true,
        ))
    }

    fn for_joins(joins: &[TableWithJoins], join_group: bool) -> Self {
        let mut scope = Self {
            join_group,
            ..Self::default()
        };
        for from in joins {
            scope.add_join(from);
        }
        scope.visible = scope.bindings.len();
        scope
    }

    pub(super) fn has_alias(&self, alias: &str) -> bool {
        self.bindings[..self.visible]
            .iter()
            .any(|binding| binding.alias.as_deref() == Some(alias))
    }

    pub(super) fn has_column(&self, column: &str) -> bool {
        self.bindings[..self.visible].iter().any(|binding| {
            binding
                .columns
                .as_ref()
                .is_some_and(|columns| columns.iter().any(|name| name == column))
        })
    }

    pub(super) fn unknown_columns(&self) -> bool {
        self.bindings[..self.visible]
            .iter()
            .any(|binding| binding.columns.is_none())
    }

    pub(super) fn source_limit(&self, factor: &TableFactor) -> Option<usize> {
        self.source_limits.get(&std::ptr::from_ref(factor)).copied()
    }

    fn add_join(&mut self, from: &TableWithJoins) {
        self.add_factor(&from.relation);
        for join in &from.joins {
            self.add_factor(&join.relation);
            let constraint = match &join.join_operator {
                JoinOperator::Join(c)
                | JoinOperator::Inner(c)
                | JoinOperator::Left(c)
                | JoinOperator::LeftOuter(c)
                | JoinOperator::Right(c)
                | JoinOperator::RightOuter(c)
                | JoinOperator::FullOuter(c) => c,
                _ => continue,
            };
            if let JoinConstraint::UsingAlias(columns, alias) = constraint {
                self.bindings.push(Binding {
                    alias: Some(ident_key(alias)),
                    columns: Some(
                        columns
                            .iter()
                            .filter_map(object_name_ident)
                            .map(ident_key)
                            .collect(),
                    ),
                });
            }
        }
    }

    fn add_factor(&mut self, factor: &TableFactor) {
        if let TableFactor::NestedJoin {
            table_with_joins,
            alias: None,
        } = factor
        {
            self.add_join(table_with_joins);
            return;
        }
        let lateral = match factor {
            TableFactor::Derived { lateral, .. } => Some(*lateral),
            TableFactor::NestedJoin { .. } => Some(true),
            TableFactor::Function { .. }
            | TableFactor::Table { args: Some(_), .. }
            | TableFactor::UNNEST { .. }
            | TableFactor::TableFunction { .. } => Some(true),
            _ => None,
        };
        if let Some(lateral) = lateral {
            let limit = if lateral { self.bindings.len() } else { 0 };
            self.source_limits.insert(factor, limit);
        }
        let alias = match factor {
            TableFactor::Derived { alias, .. }
            | TableFactor::NestedJoin { alias, .. }
            | TableFactor::Function { alias, .. }
            | TableFactor::TableFunction { alias, .. }
            | TableFactor::UNNEST { alias, .. } => {
                alias.as_ref().map(|alias| ident_key(&alias.name))
            }
            _ => super::super::super::helpers::qualifier(factor),
        };
        self.bindings.push(Binding {
            alias,
            columns: derived_columns(factor),
        });
    }
}

fn derived_columns(factor: &TableFactor) -> Option<Vec<String>> {
    let TableFactor::Derived {
        subquery, alias, ..
    } = factor
    else {
        return None;
    };
    let mut labels = match leftmost(&subquery.body) {
        SetExpr::Select(select) => select
            .projection
            .iter()
            .map(item_label)
            .collect::<Option<Vec<_>>>()?,
        SetExpr::Values(values) => values_labels(values),
        _ => return None,
    };
    if let Some(alias) = alias {
        for (label, column) in labels.iter_mut().zip(&alias.columns) {
            *label = ident_key(&column.name);
        }
    }
    Some(labels)
}

fn values_labels(values: &Values) -> Vec<String> {
    (1..=values.rows.first().map_or(0, |row| row.len()))
        .map(|number| format!("column{number}"))
        .collect()
}

fn leftmost(mut body: &SetExpr) -> &SetExpr {
    loop {
        match body {
            SetExpr::Query(query) => body = &query.body,
            SetExpr::SetOperation { left, .. } => body = left,
            _ => return body,
        }
    }
}

fn item_label(item: &SelectItem) -> Option<String> {
    match item {
        SelectItem::ExprWithAlias { alias, .. } => Some(ident_key(alias)),
        SelectItem::UnnamedExpr(expr) => implicit_output_label(expr),
        _ => None,
    }
}
