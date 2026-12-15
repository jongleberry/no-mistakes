use super::{rows::compare_keys, triggers};
use no_mistakes_postgres_engine::{
    statements::lock_writes::{LockWriteFacts, RowAccess},
    EmbeddedSqlCall, EmbeddedSqlFileFacts, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use std::collections::{BTreeMap, BTreeSet};

type WriteRef<'a> = (&'a RowAccess, &'a EmbeddedSqlCall);
type TransactionWrites<'a> = BTreeMap<u32, BTreeMap<&'a str, Vec<WriteRef<'a>>>>;

pub(super) fn collect<'a>(
    embedded: &'a EmbeddedSqlFileFacts,
    grouped: &BTreeMap<usize, Vec<&'a SqlStatementFileFacts>>,
    trigger_disabled: &BTreeSet<u32>,
    triggers: &triggers::Triggers<'_>,
) -> (Writes<'a>, BTreeMap<u32, BTreeSet<String>>) {
    let mut writes = Writes::default();
    let mut trigger_relations: BTreeMap<u32, BTreeSet<String>> = BTreeMap::new();
    for (index, call) in embedded.calls.iter().enumerate() {
        let Some(id) = call.transaction_id.or(call.caller_transaction_id) else {
            continue;
        };
        let Some(versions) = grouped.get(&index) else {
            continue;
        };
        if versions.len() == 1
            && call.execution_unconditional
            && (call.executor_transaction_known || call.execution_awaited)
            && (call.execution_awaited
                || !embedded
                    .transaction_callbacks
                    .parents
                    .contains_key(&call.execution_scope))
        {
            if call.executor_transaction_known && !trigger_disabled.contains(&id) {
                trigger_relations
                    .entry(id)
                    .or_default()
                    .extend(triggers.relations(&versions[0].lock_writes.trigger_writes));
            }
            writes.insert(id, &versions[0].lock_writes, call);
        }
    }
    (writes, trigger_relations)
}
#[derive(Default)]
pub(super) struct Writes<'a> {
    relations: TransactionWrites<'a>,
    upserts: TransactionWrites<'a>,
    suffixes: BTreeMap<u32, BTreeMap<&'a str, BTreeSet<&'a str>>>,
}
impl<'a> Writes<'a> {
    pub fn insert(
        &mut self,
        transaction: u32,
        facts: &'a LockWriteFacts,
        call: &'a EmbeddedSqlCall,
    ) {
        for write in &facts.writes {
            self.insert_write(transaction, write, call);
        }
        for (relation, write) in facts
            .upsert_write_keys
            .iter()
            .filter_map(|write| Some((write.relation.as_deref()?, write)))
        {
            self.upserts
                .entry(transaction)
                .or_default()
                .entry(relation)
                .or_default()
                .push((write, call));
        }
    }

    pub fn matches_upsert(
        &self,
        transaction: u32,
        relation: &str,
        lock: &RowAccess,
        call: &EmbeddedSqlCall,
    ) -> Option<bool> {
        let candidates = self
            .upserts
            .get(&transaction)
            .and_then(|relations| relations.get(relation))
            .filter(|_| lock.has_predicate);
        let mut unknown = false;
        for (write, write_call) in candidates.into_iter().flatten() {
            if lock
                .key
                .as_ref()
                .zip(write.key.as_ref())
                .is_some_and(|((lock_column, _), (write_column, _))| lock_column != write_column)
            {
                continue;
            }
            match compare_keys(lock, call, write, write_call) {
                Some(true) => return Some(true),
                Some(false) => {}
                None => unknown = true,
            }
        }
        (!unknown).then_some(false)
    }

    fn insert_write(&mut self, transaction: u32, write: &'a RowAccess, call: &'a EmbeddedSqlCall) {
        let Some(relation) = write.relation.as_deref() else {
            return;
        };
        self.relations
            .entry(transaction)
            .or_default()
            .entry(relation)
            .or_default()
            .push((write, call));
        self.suffixes
            .entry(transaction)
            .or_default()
            .entry(relation_suffix_key(relation))
            .or_default()
            .insert(relation);
    }
    pub fn for_relation(&self, transaction: u32, relation: &str) -> (&[WriteRef<'a>], bool) {
        let candidates = self
            .relations
            .get(&transaction)
            .and_then(|relations| relations.get(relation))
            .map(Vec::as_slice)
            .unwrap_or_default();
        let ambiguous = self
            .suffixes
            .get(&transaction)
            .and_then(|suffixes| suffixes.get(relation_suffix_key(relation)))
            .is_some_and(|relations| relations.len() > 1 || !relations.contains(relation));
        (candidates, ambiguous)
    }
}
