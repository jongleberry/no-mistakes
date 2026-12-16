/// A read only handles a later deletion when it occurs on every path
/// reaching that deletion. Loss on any surviving path is still relevant.
#[derive(Clone, Copy, Default)]
pub(crate) struct Fields {
    pub read: u8,
    pub removed: u8,
    pub stripped: u8,
    /// Some path consumed items without reading the corresponding cursor yet.
    pub pending_items: bool,
}

impl Fields {
    pub fn join(&mut self, other: Self) {
        self.read &= other.read;
        self.removed |= other.removed;
        self.stripped |= other.stripped;
        self.pending_items |= other.pending_items;
    }
}

/// Keep physical removal separate from loss of an unread value. A batch
/// retry can inspect the subset without passing it back to the caller.
#[derive(Default)]
pub(crate) struct Loss {
    pub unread: u8,
    pub stripped: u8,
}
