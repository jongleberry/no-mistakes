use super::{
    index_effects::LiveDefinitions, search_path::SearchPath, session::Session,
    table_parents::TableParents, temporaries::Temporaries,
};
use std::rc::Rc;

#[derive(Clone)]
struct Snapshot<'a> {
    live: Rc<LiveDefinitions<'a>>,
    origins: Rc<super::session::Origins<'a>>,
    parents: TableParents,
    temporaries: Temporaries,
    search_path: SearchPath,
}

struct Open<'a> {
    /// `None` once an incomplete file hid part of the transaction.
    start: Option<Snapshot<'a>>,
    savepoints: Option<Vec<(String, Snapshot<'a>)>>,
}

#[derive(Default)]
pub(super) struct Transactions<'a> {
    open: Option<Open<'a>>,
    /// An incomplete file may have opened or closed a transaction.
    unknown: bool,
    // DISCARD TEMP clears names but cannot restore a lost transaction snapshot.
    lost_at: Option<super::Site>,
}

impl<'a> Session<'a> {
    fn snapshot(&self) -> Snapshot<'a> {
        Snapshot {
            live: Rc::clone(&self.live),
            origins: Rc::clone(&self.origins),
            parents: self.parents.clone(),
            temporaries: self.temporaries.clone(),
            search_path: self.search_path.clone(),
        }
    }

    fn restore(&mut self, snapshot: Snapshot<'a>, search_path: bool) {
        self.live = snapshot.live;
        self.origins = snapshot.origins;
        self.parents = snapshot.parents;
        self.temporaries = snapshot.temporaries;
        if search_path {
            self.search_path = snapshot.search_path;
        } else {
            // end() already restored the path and handled AND CHAIN.
            self.search_path.lost_at = snapshot.search_path.lost_at;
        }
    }

    fn forget_state(&mut self) {
        self.clear_definitions();
        let site = self
            .transactions
            .lost_at
            .clone()
            .or_else(|| self.temporaries.first_opaque.clone());
        self.doubt_origins(site.clone());
        // A rollback can lose the transaction snapshot after temporary names
        // were already uncertain. Only fill the gap left by e.g. DISCARD TEMP.
        if self.temporaries.first_opaque.is_none() {
            self.temporaries.first_opaque = site;
        }
        self.parents = TableParents::unknown();
        self.temporaries.forget();
    }

    pub(super) fn in_transaction(&self) -> bool {
        self.transactions.open.is_some() || self.transactions.unknown
    }

    pub(super) fn disconnect(&mut self) {
        if self.transactions.open.is_some() {
            self.end(false, true);
        }
    }

    pub(super) fn begin(&mut self) {
        self.search_path.begin();
        if self.transactions.open.is_none() {
            let start = (!self.transactions.unknown).then(|| self.snapshot());
            self.transactions.open = Some(Open {
                start,
                savepoints: Some(Vec::new()),
            });
        }
    }

    pub(super) fn end(&mut self, chain: bool, rolled_back: bool) {
        self.search_path.end(chain, rolled_back);
        let active = self.in_transaction();
        let start = self.transactions.open.take().and_then(|open| open.start);
        self.transactions.unknown = false;
        if !rolled_back {
            self.temporaries.commit();
        } else if let Some(start) = start {
            self.restore(start, false);
        } else if active {
            self.forget_state();
        }
        self.transactions.lost_at = None;
        if chain && active {
            self.begin();
        }
    }

    pub(super) fn savepoint(&mut self, name: &str) {
        if self.transactions.open.is_none() {
            return;
        }
        let snapshot = self.snapshot();
        if let Some(Open {
            savepoints: Some(savepoints),
            ..
        }) = &mut self.transactions.open
        {
            savepoints.push((name.to_owned(), snapshot));
        }
    }

    pub(super) fn rollback_to(&mut self, name: &str) {
        let Some(open) = &mut self.transactions.open else {
            if self.transactions.unknown {
                self.forget_state();
                self.search_path.invalidate();
            }
            return;
        };
        let snapshot = open.savepoints.as_mut().and_then(|savepoints| {
            let at = savepoints.iter().rposition(|(saved, _)| saved == name)?;
            savepoints.truncate(at + 1);
            Some(savepoints[at].1.clone())
        });
        match snapshot {
            Some(snapshot) => self.restore(snapshot, true),
            None => {
                self.forget_state();
                self.search_path.invalidate();
            }
        }
    }

    pub(super) fn release(&mut self, name: &str) {
        if let Some(Open {
            savepoints: Some(savepoints),
            ..
        }) = &mut self.transactions.open
        {
            if let Some(at) = savepoints.iter().rposition(|(saved, _)| saved == name) {
                savepoints.truncate(at);
            }
        }
    }

    /// `DISCARD ALL` cannot run inside a transaction block, so none is open after it.
    pub(super) fn discard_all(&mut self) {
        if self.transactions.open.is_none() {
            self.transactions.unknown = false;
            self.transactions.lost_at = None;
        }
    }

    pub(super) fn invalidate_transactions(&mut self, site: Option<super::Site>) {
        if let Some(open) = &mut self.transactions.open {
            open.start = None;
            open.savepoints = None;
        }
        if self.transactions.lost_at.is_none() {
            self.transactions.lost_at = site;
        }
        self.transactions.unknown = true;
    }
}
