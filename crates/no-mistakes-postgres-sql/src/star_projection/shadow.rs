use crate::fx::FxHashSet;
use crate::idents::{ident_key, object_name_key};
use sqlparser::ast::{TableFactor, TableWithJoins};

/// One frame per nested select. Until its FROM clause starts, every FROM alias
/// hides a name (projection). From then on only the aliases already visited
/// do, so a FROM item's body and a JOIN's ON condition never see later items,
/// an aliased JOIN group hides its component aliases once it ends, and a
/// non-LATERAL derived body or TABLESAMPLE argument sees none of its own FROM's aliases.
#[derive(Default)]
pub(super) struct Shadows(Vec<Frame>);

#[derive(Default)]
struct Frame {
    full: FxHashSet<String>,
    visible: FxHashSet<String>,
    started: bool,
    suspended: usize,
    before_factor: Vec<(FxHashSet<String>, bool)>,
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

    pub(super) fn enter_factor(&mut self, factor: &TableFactor) {
        if let Some(frame) = self.0.last_mut() {
            frame.started = true;
            let isolated = matches!(
                factor,
                TableFactor::Derived { lateral: false, .. }
                    | TableFactor::Table {
                        sample: Some(_),
                        ..
                    }
            );
            frame.suspended += usize::from(isolated);
            frame.before_factor.push((frame.visible.clone(), isolated));
        }
    }

    pub(super) fn leave_factor(&mut self, factor: &TableFactor) {
        if let Some(frame) = self.0.last_mut() {
            let (before, isolated) = frame.before_factor.pop().unwrap_or_default();
            frame.suspended -= usize::from(isolated);
            if matches!(factor, TableFactor::NestedJoin { alias: Some(_), .. }) {
                frame.visible = before;
            }
            frame.visible.extend(own_name(factor));
        }
    }

    pub(super) fn hides(&self, name: &str) -> bool {
        self.0.iter().any(|frame| {
            if !frame.started {
                frame.full.contains(name)
            } else {
                frame.suspended == 0 && frame.visible.contains(name)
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
