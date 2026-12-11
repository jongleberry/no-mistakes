use super::super::state::{DoScope, TxState};
use super::super::{Command, Marker};
use super::RenameEvent;
use crate::idents::{relation_part_key, relation_suffix_key};
use crate::types::{SqlCreationNamespace, SqlTableSchemaEvent};

pub(super) struct ProjectState {
    pub(super) rolled_back: Vec<Option<(usize, usize)>>,
    pub(super) drops: Vec<SqlTableSchemaEvent>,
    pub(super) tx: TxState,
    pub(super) do_scope: Option<DoScope>,
    pub(super) expire_autocommit: bool,
}

impl ProjectState {
    pub(super) fn sync_do_scope(
        &mut self,
        order: &[usize],
        statement_end: &impl Fn(usize) -> Option<(usize, usize)>,
    ) {
        if let Some(scope) = self.do_scope.take() {
            if order.first() == Some(&scope.do_ord) {
                self.do_scope = Some(scope);
            } else {
                scope.finish(statement_end, &mut self.tx.session_temps, &mut self.drops);
            }
        }
    }

    pub(super) fn apply_rename(&mut self, rename: &RenameEvent<'_>) {
        let is_temp = rename
            .table
            .schema
            .as_deref()
            .is_some_and(|s| relation_part_key(s) == "pg_temp")
            || (rename.table.schema.is_none() && !temp_shadowed_by_path(rename.search_path));
        if !is_temp {
            return;
        }
        let (old_bare, new_bare) = (
            relation_part_key(&rename.table.name),
            relation_part_key(rename.new),
        );
        if old_bare == new_bare || !self.tx.session_temps.remove(&old_bare) {
            return;
        }
        self.tx.session_temps.insert(new_bare.clone());
        if self.tx.on_commit_drop.remove(&old_bare).is_some() {
            self.tx
                .on_commit_drop
                .insert(new_bare.clone(), rename.new.to_owned());
        }
        if let Some(scope) = &mut self.do_scope {
            if scope.temps.remove(&old_bare).is_some() {
                scope.temps.insert(new_bare, rename.new.to_owned());
            }
        }
    }

    pub(super) fn apply_marker(
        &mut self,
        marker: &Marker,
        marker_pos: &impl Fn(&[usize]) -> (usize, usize),
        statement_end: &impl Fn(usize) -> Option<(usize, usize)>,
    ) {
        if marker.order.len() > 1 {
            if !self.tx.active && self.expire_autocommit {
                if let Some(scope) = &mut self.do_scope {
                    if scope.do_ord == marker.order[0] {
                        match &marker.command {
                            Command::PossibleCommit => {
                                scope.possible_commit(&self.tx.session_temps);
                            }
                            Command::Commit | Command::CommitAndChain => scope.commit_at(
                                marker.order.clone(),
                                marker_pos(&marker.order),
                                &mut self.tx.session_temps,
                                &mut self.drops,
                            ),
                            Command::Rollback | Command::RollbackAndChain => {
                                scope.rollback(
                                    marker_pos(&marker.order),
                                    &mut self.rolled_back,
                                    &mut self.tx.session_temps,
                                );
                            }
                            _ => {}
                        }
                    }
                }
            }
            return;
        }
        self.sync_do_scope(&marker.order, statement_end);
        self.tx
            .apply(marker, marker_pos, &mut self.rolled_back, &mut self.drops);
    }

    pub(super) fn record_event(
        &mut self,
        event: &SqlTableSchemaEvent,
        index: usize,
        order: &[usize],
    ) {
        match event {
            SqlTableSchemaEvent::Create {
                temporary: true,
                on_commit_drop,
                if_not_exists,
                relation_key,
                unqualified_table,
                ..
            } => {
                let bare = relation_suffix_key(relation_key);
                if *if_not_exists && self.tx.session_temps.contains(bare) {
                    return;
                }
                if *on_commit_drop {
                    if self.tx.active {
                        self.tx.session_temps.insert(bare.to_owned());
                        self.tx
                            .on_commit_drop
                            .insert(bare.to_owned(), unqualified_table.clone());
                    } else if self.expire_autocommit && order.len() == 1 {
                        self.rolled_back[index] = Some((0, 0));
                    } else if self.expire_autocommit {
                        self.tx.session_temps.insert(bare.to_owned());
                        if let Some(scope) = &mut self.do_scope {
                            scope
                                .temps
                                .insert(bare.to_owned(), unqualified_table.clone());
                        }
                    }
                } else {
                    self.tx.session_temps.insert(bare.to_owned());
                    if !*if_not_exists {
                        self.tx.on_commit_drop.remove(bare);
                        if let Some(scope) = &mut self.do_scope {
                            scope.temps.remove(bare);
                        }
                    }
                }
            }
            SqlTableSchemaEvent::Drop {
                relation_key,
                search_path,
                ..
            } => {
                let bare = relation_suffix_key(relation_key);
                if relation_key.starts_with("pg_temp.")
                    || (bare == relation_key && !temp_shadowed_by_path(search_path.as_ref()))
                {
                    self.tx.session_temps.remove(bare);
                    self.tx.on_commit_drop.remove(bare);
                    if let Some(scope) = &mut self.do_scope {
                        scope.temps.remove(bare);
                    }
                } else if bare == relation_key {
                    self.tx.session_temps.remove(bare);
                }
            }
            _ => {}
        }
    }
}

fn temp_shadowed_by_path(path: Option<&SqlCreationNamespace>) -> bool {
    match path {
        Some(SqlCreationNamespace::Unresolved) => true,
        Some(SqlCreationNamespace::Ordered(schemas)) => schemas
            .iter()
            .position(|schema| schema == "pg_temp")
            .is_some_and(|i| i > 0),
        _ => false,
    }
}
