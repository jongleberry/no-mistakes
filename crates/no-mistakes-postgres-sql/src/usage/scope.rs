use crate::idents::{ident_key, object_name_identity, relation_part_key};
use sqlparser::ast::{Ident, ObjectName, Query, Select, SetExpr, TableFactor, TableWithJoins};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Scope {
    pub(super) bindings: Vec<Bindings>,
    queries: Vec<QueryFrame>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct QueryFrame {
    names: Vec<String>,
    nonrecursive_children: Vec<usize>,
    visible: usize,
    tail_select: Option<usize>,
}

fn tail_select(body: &SetExpr) -> Option<usize> {
    match body {
        SetExpr::Select(select) => Some(std::ptr::from_ref(select.as_ref()).addr()),
        SetExpr::Query(query) => tail_select(&query.body),
        _ => None,
    }
}

impl Scope {
    pub(super) fn enter_query(&mut self, query: &Query) {
        if let Some(parent) = self.queries.last_mut() {
            let address = std::ptr::from_ref(query).addr();
            parent.visible = parent
                .nonrecursive_children
                .iter()
                .position(|child| *child == address)
                .unwrap_or(parent.names.len());
        }
        let mut names = Vec::new();
        let mut nonrecursive_children = Vec::new();
        if let Some(with) = &query.with {
            for cte in &with.cte_tables {
                names.push(ident_key(&cte.alias.name));
                if !with.recursive {
                    nonrecursive_children.push(std::ptr::from_ref(cte.query.as_ref()).addr());
                }
            }
        }
        let tail_select = tail_select(&query.body);
        self.bindings.push(Bindings::default());
        self.queries.push(QueryFrame {
            visible: names.len(),
            names,
            nonrecursive_children,
            tail_select,
        });
    }

    pub(super) fn leave_query(&mut self) {
        let frame = self.queries.pop();
        let bindings = self.bindings.pop();
        if let Some(parent) = self.queries.last_mut() {
            parent.visible = parent.names.len();
            if let (Some(frame), Some(bindings), Some(slot)) =
                (frame, bindings, self.bindings.last_mut())
            {
                if frame.tail_select.is_some() && frame.tail_select == parent.tail_select {
                    *slot = bindings;
                }
            }
        }
    }

    pub(super) fn leave_select(&mut self, select: &Select) {
        let Some(bindings) = self.bindings.pop() else {
            return;
        };
        if let Some(parent) = self.bindings.last_mut().filter(|_| {
            self.queries.last().and_then(|query| query.tail_select)
                == Some(std::ptr::from_ref(select).addr())
        }) {
            *parent = bindings;
        }
    }

    pub(super) fn has_cte(&self, name: &str) -> bool {
        self.queries
            .iter()
            .rev()
            .any(|frame| frame.names[..frame.visible].iter().any(|cte| cte == name))
    }

    pub(super) fn is_cte(&self, name: &ObjectName) -> bool {
        matches!(name.0.as_slice(), [part] if part.as_ident().is_some_and(|name| self.has_cte(&ident_key(name))))
    }

    pub(super) fn lookup(&self, name: &str) -> impl Iterator<Item = &String> {
        self.bindings
            .iter()
            .rev()
            .find_map(|bindings| bindings.names.get(name))
            .into_iter()
            .flatten()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Bindings {
    names: BTreeMap<String, BTreeSet<String>>,
    pub(super) tables: BTreeSet<String>,
}

impl Bindings {
    pub(super) fn table(
        &mut self,
        name: &ObjectName,
        alias: Option<&Ident>,
        cte: bool,
    ) -> BTreeSet<String> {
        let relation = object_name_identity(name);
        let targets = if cte {
            BTreeSet::new()
        } else {
            BTreeSet::from([relation.clone()])
        };
        self.tables.extend(targets.iter().cloned());
        if let Some(alias) = alias {
            self.bind(alias, &targets);
        } else if let Some(part) = name.0.last().and_then(|part| part.as_ident()) {
            self.bind(part, &targets);
            self.names
                .entry(relation)
                .or_default()
                .extend(targets.iter().cloned());
        }
        targets
    }
    pub(super) fn joined(
        &mut self,
        source: &TableWithJoins,
        scope: &Scope,
        wildcard: &mut BTreeSet<String>,
    ) -> BTreeSet<String> {
        let mut tables = self.factor(&source.relation, scope, wildcard);
        for join in &source.joins {
            let right = self.factor(&join.relation, scope, wildcard);
            if matches!(
                super::details::join_constraint(&join.join_operator),
                Some(sqlparser::ast::JoinConstraint::Natural)
            ) {
                wildcard.extend(tables.iter().chain(&right).cloned());
            }
            tables.extend(right);
        }
        tables
    }
    pub(super) fn factor(
        &mut self,
        source: &TableFactor,
        scope: &Scope,
        wildcard: &mut BTreeSet<String>,
    ) -> BTreeSet<String> {
        match source {
            TableFactor::Table {
                name,
                alias,
                args: None,
                ..
            } => {
                let targets = self.table(
                    name,
                    alias.as_ref().map(|alias| &alias.name),
                    scope.is_cte(name),
                );
                if alias
                    .as_ref()
                    .is_some_and(|alias| !alias.columns.is_empty())
                {
                    wildcard.extend(targets.iter().cloned());
                }
                targets
            }
            TableFactor::Table {
                name,
                alias: None,
                args: Some(_),
                ..
            }
            | TableFactor::Function {
                name, alias: None, ..
            } => {
                if let Some(part) = name.0.last().and_then(|part| part.as_ident()) {
                    self.bind(part, &BTreeSet::new());
                }
                BTreeSet::new()
            }
            TableFactor::NestedJoin {
                table_with_joins,
                alias,
            } => {
                if let Some(alias) = alias {
                    let tables = Self::default().joined(table_with_joins, scope, wildcard);
                    self.bind(&alias.name, &tables);
                    self.tables.extend(tables.iter().cloned());
                    tables
                } else {
                    self.joined(table_with_joins, scope, wildcard)
                }
            }
            TableFactor::Table {
                alias: Some(alias), ..
            }
            | TableFactor::Derived {
                alias: Some(alias), ..
            }
            | TableFactor::Function {
                alias: Some(alias), ..
            }
            | TableFactor::TableFunction {
                alias: Some(alias), ..
            }
            | TableFactor::UNNEST {
                alias: Some(alias), ..
            } => {
                self.bind(&alias.name, &BTreeSet::new());
                BTreeSet::new()
            }
            _ => BTreeSet::new(),
        }
    }
    fn bind(&mut self, alias: &Ident, tables: &BTreeSet<String>) {
        self.names
            .entry(relation_part_key(&ident_key(alias)))
            .or_default()
            .extend(tables.iter().cloned());
    }
}
