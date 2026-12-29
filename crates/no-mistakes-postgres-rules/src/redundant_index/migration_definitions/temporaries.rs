use std::collections::BTreeMap;

/// Temporary relation names the session can still see, keyed by unqualified name.
#[derive(Clone, Default)]
pub(super) struct Temporaries {
    /// The value is `true` for `ON COMMIT DROP`.
    names: BTreeMap<String, bool>,
    /// Opaque statements may have created temporary relations.
    unknown: bool,
    pub(super) first_opaque: Option<super::Site>,
}

impl Temporaries {
    pub(super) fn create(&mut self, name: &str, on_commit_drop: bool) {
        // A repeated `CREATE TEMP TABLE IF NOT EXISTS` keeps the first table's policy.
        self.names.entry(name.to_owned()).or_insert(on_commit_drop);
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.names.contains_key(name)
    }

    pub(super) fn unknown(&self) -> bool {
        self.unknown
    }

    pub(super) fn drop(&mut self, name: &str) {
        self.names.remove(name);
    }

    pub(super) fn rename(&mut self, from: &str, to: &str) {
        if let Some(on_commit_drop) = self.names.remove(from) {
            self.names.insert(to.to_owned(), on_commit_drop);
        }
    }

    pub(super) fn commit(&mut self) {
        self.names.retain(|_, on_commit_drop| !*on_commit_drop);
    }

    /// Opaque statements may have created, dropped, or renamed any temporary relation, so
    /// names recorded before them are no longer certain either.
    pub(super) fn forget(&mut self) {
        self.names.clear();
        self.unknown = true;
    }

    /// Cascading drops cannot create temporary relations; they only cast doubt on
    /// temporary names the session is still tracking.
    pub(super) fn drop_unknown(&mut self) {
        if !self.names.is_empty() {
            self.names.clear();
            self.unknown = true;
        }
    }
}
