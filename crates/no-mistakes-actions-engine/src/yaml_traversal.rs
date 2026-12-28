//! Bounded traversal of YAML aliases that recursive workflow readers share.

use crate::yaml_document::Document;

pub struct AliasTraversal {
    remaining: usize,
    limited: bool,
}

impl AliasTraversal {
    pub fn new(document: &Document) -> Self {
        Self {
            remaining: document
                .nodes
                .len()
                .saturating_mul(4)
                .saturating_add(100_000),
            limited: false,
        }
    }

    pub fn charge(&mut self) -> bool {
        if self.remaining == 0 {
            self.limited = true;
            return false;
        }
        self.remaining -= 1;
        true
    }

    pub fn limit(&mut self) {
        self.limited = true;
    }

    pub fn limited(&self) -> bool {
        self.limited
    }
}
