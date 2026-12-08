use super::{Command, Marker};
use crate::types::SqlTableSchemaEvent;
use std::collections::{BTreeMap, BTreeSet};

mod do_scope;
use do_scope::synthetic_drop;
pub(super) use do_scope::DoScope;

type SavepointState = (String, usize, BTreeSet<String>, BTreeMap<String, String>);

#[derive(Default)]
pub(super) struct TxState {
    pub(super) active: bool,
    pub(super) pending: Vec<usize>,
    pub(super) session_temps: BTreeSet<String>,
    pub(super) saved_temps: BTreeSet<String>,
    pub(super) on_commit_drop: BTreeMap<String, String>,
    pub(super) savepoints: Vec<SavepointState>,
}

impl TxState {
    pub(super) fn apply(
        &mut self,
        marker: &Marker,
        marker_pos: &impl Fn(&[usize]) -> (usize, usize),
        rolled_back: &mut [Option<(usize, usize)>],
        drops: &mut Vec<SqlTableSchemaEvent>,
    ) {
        match &marker.command {
            Command::Begin if !self.active => {
                self.active = true;
                self.pending.clear();
                self.savepoints.clear();
                self.on_commit_drop.clear();
                self.saved_temps = self.session_temps.clone();
            }
            Command::Commit if self.active => {
                self.commit(marker, marker_pos, rolled_back, drops, false);
            }
            Command::CommitAndChain if self.active => {
                self.commit(marker, marker_pos, rolled_back, drops, true);
            }
            Command::Rollback if self.active => {
                self.rollback(marker_pos(&marker.order), rolled_back, false);
            }
            Command::RollbackAndChain if self.active => {
                self.rollback(marker_pos(&marker.order), rolled_back, true);
            }
            Command::Savepoint(name) if self.active => {
                self.savepoints.push((
                    name.clone(),
                    self.pending.len(),
                    self.session_temps.clone(),
                    self.on_commit_drop.clone(),
                ));
            }
            Command::RollbackTo(name) if self.active => {
                self.rollback_to(name, marker_pos(&marker.order), rolled_back);
            }
            Command::Release(name) if self.active => {
                if let Some(at) = self.savepoints.iter().rposition(|(cur, ..)| cur == name) {
                    self.savepoints.truncate(at);
                }
            }
            _ => {}
        }
    }

    fn commit(
        &mut self,
        marker: &Marker,
        marker_pos: &impl Fn(&[usize]) -> (usize, usize),
        rolled_back: &mut [Option<(usize, usize)>],
        drops: &mut Vec<SqlTableSchemaEvent>,
        chain: bool,
    ) {
        for index in self.pending.drain(..) {
            rolled_back[index] = None;
        }
        let pos = marker_pos(&marker.order);
        for (bare, unqualified_table) in std::mem::take(&mut self.on_commit_drop) {
            self.session_temps.remove(&bare);
            drops.push(synthetic_drop(
                marker.order.clone(),
                pos,
                &bare,
                unqualified_table,
            ));
        }
        self.savepoints.clear();
        self.active = chain;
        if chain {
            self.saved_temps = self.session_temps.clone();
        }
    }

    fn rollback(
        &mut self,
        pos: (usize, usize),
        rolled_back: &mut [Option<(usize, usize)>],
        chain: bool,
    ) {
        for index in self.pending.drain(..) {
            rolled_back[index] = Some(pos);
        }
        self.savepoints.clear();
        self.session_temps = self.saved_temps.clone();
        self.on_commit_drop.clear();
        self.active = chain;
    }

    fn rollback_to(
        &mut self,
        name: &str,
        pos: (usize, usize),
        rolled_back: &mut [Option<(usize, usize)>],
    ) {
        let Some(at) = self.savepoints.iter().rposition(|(cur, ..)| cur == name) else {
            return;
        };
        let keep = self.savepoints[at].1;
        for index in self.pending.drain(keep..) {
            rolled_back[index] = Some(pos);
        }
        self.session_temps = self.savepoints[at].2.clone();
        self.on_commit_drop = self.savepoints[at].3.clone();
        self.savepoints.truncate(at + 1);
    }
}
