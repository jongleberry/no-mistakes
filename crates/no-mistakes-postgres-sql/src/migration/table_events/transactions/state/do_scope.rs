use crate::types::SqlTableSchemaEvent;
use std::collections::{BTreeMap, BTreeSet};

pub(in super::super) struct DoScope {
    pub(in super::super) do_ord: usize,
    pub(in super::super) last_pos: (usize, usize),
    pub(in super::super) temps: BTreeMap<String, String>,
    pending: Vec<usize>,
    saved_temps: BTreeSet<String>,
}

impl DoScope {
    pub(in super::super) fn new(
        do_ord: usize,
        last_pos: (usize, usize),
        session: &BTreeSet<String>,
    ) -> Self {
        Self {
            do_ord,
            last_pos,
            temps: BTreeMap::new(),
            pending: Vec::new(),
            saved_temps: session.clone(),
        }
    }

    pub(in super::super) fn push_event(&mut self, index: usize, pos: (usize, usize)) {
        self.last_pos = pos;
        self.pending.push(index);
    }

    pub(in super::super) fn commit_at(
        &mut self,
        order: Vec<usize>,
        pos: (usize, usize),
        session_temps: &mut BTreeSet<String>,
        drops: &mut Vec<SqlTableSchemaEvent>,
    ) {
        self.pending.clear();
        for (bare, unqualified_table) in std::mem::take(&mut self.temps) {
            session_temps.remove(&bare);
            drops.push(synthetic_drop(order.clone(), pos, &bare, unqualified_table));
        }
        self.saved_temps = session_temps.clone();
    }

    pub(in super::super) fn rollback(
        &mut self,
        pos: (usize, usize),
        rolled_back: &mut [Option<(usize, usize)>],
        session_temps: &mut BTreeSet<String>,
    ) {
        for index in self.pending.drain(..) {
            rolled_back[index] = Some(pos);
        }
        self.temps.clear();
        *session_temps = self.saved_temps.clone();
    }

    pub(in super::super) fn possible_commit(&mut self, session_temps: &BTreeSet<String>) {
        self.pending.clear();
        self.saved_temps.clone_from(session_temps);
    }

    pub(in super::super) fn finish(
        self,
        statement_end: &impl Fn(usize) -> Option<(usize, usize)>,
        session_temps: &mut BTreeSet<String>,
        drops: &mut Vec<SqlTableSchemaEvent>,
    ) {
        if self.temps.is_empty() {
            return;
        }
        let pos = statement_end(self.do_ord).unwrap_or(self.last_pos);
        for (bare, unqualified_table) in self.temps {
            session_temps.remove(&bare);
            drops.push(synthetic_drop(
                vec![self.do_ord, usize::MAX],
                pos,
                &bare,
                unqualified_table,
            ));
        }
    }
}

pub(in super::super) fn synthetic_drop(
    source_order: Vec<usize>,
    (line, position_column): (usize, usize),
    bare: &str,
    unqualified_table: String,
) -> SqlTableSchemaEvent {
    let key = format!("pg_temp.{bare}");
    SqlTableSchemaEvent::Drop {
        if_exists: false,
        on_commit_only: true,
        source_order,
        line,
        position_column,
        execution_position: None,
        search_path: None,
        table: key.clone(),
        relation_key: key,
        unqualified_table,
    }
}
