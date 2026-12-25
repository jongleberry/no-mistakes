use crate::GlobItem;

pub fn part(_: GlobItem) {
    crate::written_out();
    bare();
}

pub mod through_glob {
    use super::*;

    pub fn through_glob(_: SuperItem) {}
}

#[path = "inner.rs"]
mod inner;
