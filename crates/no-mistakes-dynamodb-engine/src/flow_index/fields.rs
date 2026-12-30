use super::Response;
use crate::facts::DynamoOpKind;

pub(crate) const CURSOR: u8 = 1;
pub(crate) const KEYS: u8 = 2;
pub(crate) const ITEMS: u8 = 4;

pub(crate) fn subset_mask(field: &str) -> u8 {
    match field {
        "UnprocessedKeys" => KEYS,
        "UnprocessedItems" => ITEMS,
        _ => 0,
    }
}

pub(crate) fn response_mask(operation: DynamoOpKind) -> u8 {
    match operation {
        DynamoOpKind::BatchGetItem => KEYS,
        DynamoOpKind::BatchWriteItem => ITEMS,
        _ => CURSOR,
    }
}

/// A read only handles a later deletion when it occurs on every path
/// reaching that deletion. Loss on any surviving path is still relevant.
#[derive(Clone, Copy, Default)]
pub(crate) struct Fields {
    pub read: u8,
    pub removed: u8,
    pub stripped: u8,
    pub possible_cursor_strip: bool,
    pub known_cursor_target: bool,
    pub cursor_absent: bool,
    pub cursor_handled_at_join: bool,
    pub attempted_cursor_read: bool,
    /// Some path consumed items without reading the corresponding cursor yet.
    pub pending_items: bool,
    pub key_passed_back: bool,
}

impl Fields {
    pub fn cursor_accounted_for(&self) -> bool {
        self.cursor_absent || self.cursor_handled_at_join || self.read & CURSOR != 0
    }

    pub fn join(&mut self, other: Self) {
        self.cursor_handled_at_join = self.cursor_accounted_for() && other.cursor_accounted_for();
        self.read &= other.read;
        self.removed |= other.removed;
        self.stripped |= other.stripped;
        self.possible_cursor_strip |= other.possible_cursor_strip;
        self.known_cursor_target |= other.known_cursor_target;
        self.cursor_absent &= other.cursor_absent;
        self.attempted_cursor_read &= other.attempted_cursor_read;
        self.pending_items |= other.pending_items;
        self.key_passed_back &= other.key_passed_back;
    }
}

/// Keep physical removal separate from loss of an unread value. A batch
/// retry can inspect the subset without passing it back to the caller.
#[derive(Default)]
pub(crate) struct Loss {
    pub unread: u8,
    pub stripped: u8,
}

impl Response {
    pub(crate) fn field_loss(&self, op: DynamoOpKind) -> (bool, bool) {
        let relevant = response_mask(op);
        (
            self.loss.unread & relevant != 0,
            self.loss.stripped & relevant != 0,
        )
    }
}
