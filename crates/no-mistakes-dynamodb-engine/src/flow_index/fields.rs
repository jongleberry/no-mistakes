/// A read only handles a later deletion when it occurs on every path
/// reaching that deletion. Loss on any surviving path is still relevant.
#[derive(Clone, Copy, Default)]
pub(crate) struct Fields {
    pub read: u8,
    pub removed: u8,
    pub consumed_items: bool,
}

impl Fields {
    pub fn join(&mut self, other: Self) {
        self.read &= other.read;
        self.removed |= other.removed;
        self.consumed_items |= other.consumed_items;
    }
}
