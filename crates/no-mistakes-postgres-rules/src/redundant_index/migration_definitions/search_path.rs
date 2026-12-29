#[derive(Clone)]
pub(super) struct SearchPath {
    known: bool,
    pub(super) lost_at: Option<super::Site>,
    transaction: Option<Transaction>,
    file_local: Option<bool>,
}

#[derive(Clone)]
struct Transaction {
    original: bool,
    session_override: Option<bool>,
}

impl Default for SearchPath {
    fn default() -> Self {
        Self {
            known: true,
            lost_at: None,
            transaction: None,
            file_local: None,
        }
    }
}

impl SearchPath {
    pub(super) fn known(&self) -> bool {
        self.known
    }

    pub(super) fn begin(&mut self) {
        self.transaction.get_or_insert(Transaction {
            original: self.file_local.take().unwrap_or(self.known),
            session_override: None,
        });
    }

    pub(super) fn set(&mut self, default: bool, local: bool) {
        if local {
            if self.transaction.is_none() {
                self.file_local.get_or_insert(self.known);
            }
            self.known = false;
        } else {
            self.file_local = None;
            // A session-level change applies at once; commit keeps it and rollback restores
            // the transaction's original path.
            if let Some(transaction) = &mut self.transaction {
                transaction.session_override = Some(default);
            }
            self.known = default;
            if default {
                self.lost_at = None;
            }
        }
    }

    pub(super) fn end(&mut self, chain: bool, rolled_back: bool) {
        self.finish_file();
        if let Some(transaction) = self.transaction.take() {
            self.known = if rolled_back {
                transaction.original
            } else {
                transaction.session_override.unwrap_or(transaction.original)
            };
        }
        if chain {
            self.begin();
        }
    }

    pub(super) fn barrier(&mut self) {
        if let Some(override_known) = self
            .transaction
            .as_mut()
            .and_then(|transaction| transaction.session_override.as_mut())
        {
            *override_known = false;
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.known = false;
        self.file_local = None;
        if let Some(transaction) = &mut self.transaction {
            transaction.original = false;
            transaction.session_override = Some(false);
        }
    }

    pub(super) fn finish_file(&mut self) {
        if let Some(original) = self.file_local.take() {
            self.known = original;
        }
    }
}
