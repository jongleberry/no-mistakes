use crate::fx::FxHashSet;
use crate::idents::{ident_key, object_name_key};
use sqlparser::ast::{TableFactor, TableWithJoins};

/// One frame per nested select. A FROM alias hides a name in the select's own
/// projection and predicates, but inside a FROM item's body only the aliases
/// of earlier items are in scope.
#[derive(Default)]
pub(super) struct Shadows(Vec<Frame>);

#[derive(Default)]
struct Frame {
    full: FxHashSet<String>,
    visible: FxHashSet<String>,
    in_from: usize,
}

impl Shadows {
    pub(super) fn enter_select(&mut self, from: &[TableWithJoins]) {
        self.0.push(Frame {
            full: local_names(from),
            ..Frame::default()
        });
    }

    pub(super) fn leave_select(&mut self) {
        self.0.pop();
    }

    pub(super) fn enter_factor(&mut self) {
        if let Some(frame) = self.0.last_mut() {
            frame.in_from += 1;
        }
    }

    pub(super) fn leave_factor(&mut self, factor: &TableFactor) {
        if let Some(frame) = self.0.last_mut() {
            frame.in_from -= 1;
            frame.visible.extend(own_name(factor));
        }
    }

    pub(super) fn hides(&self, name: &str) -> bool {
        self.0.iter().any(|frame| {
            if frame.in_from > 0 {
                frame.visible.contains(name)
            } else {
                frame.full.contains(name)
            }
        })
    }
}

fn local_names(from: &[TableWithJoins]) -> FxHashSet<String> {
    let mut names = FxHashSet::default();
    for table in from {
        add_factor(&table.relation, &mut names);
        for join in &table.joins {
            add_factor(&join.relation, &mut names);
        }
    }
    names
}

fn add_factor(factor: &TableFactor, names: &mut FxHashSet<String>) {
    if let TableFactor::NestedJoin {
        table_with_joins,
        alias: None,
    } = factor
    {
        names.extend(local_names(std::slice::from_ref(table_with_joins)));
    } else {
        names.extend(own_name(factor));
    }
}

pub(super) fn own_name(factor: &TableFactor) -> Option<String> {
    match factor {
        TableFactor::NestedJoin {
            alias: Some(alias), ..
        }
        | TableFactor::Derived {
            alias: Some(alias), ..
        }
        | TableFactor::TableFunction {
            alias: Some(alias), ..
        }
        | TableFactor::Function {
            alias: Some(alias), ..
        }
        | TableFactor::Table {
            alias: Some(alias), ..
        } => Some(ident_key(&alias.name)),
        TableFactor::Table { name, .. } => Some(object_name_key(name)),
        _ => None,
    }
}
