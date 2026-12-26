//! Bounded traversal of YAML aliases that recursive workflow readers share.

use crate::yaml_document::Document;

pub(crate) struct AliasTraversal {
    remaining: usize,
    limited: bool,
}

impl AliasTraversal {
    pub(crate) fn new(document: &Document) -> Self {
        Self {
            remaining: document
                .nodes
                .len()
                .saturating_mul(4)
                .saturating_add(100_000),
            limited: false,
        }
    }

    pub(crate) fn charge(&mut self) -> bool {
        if self.remaining == 0 {
            self.limited = true;
            return false;
        }
        self.remaining -= 1;
        true
    }

    pub(crate) fn limit(&mut self) {
        self.limited = true;
    }

    pub(crate) fn limited(&self) -> bool {
        self.limited
    }
}
