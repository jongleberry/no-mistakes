//! The first diagnostic's offset of the recovered program being analyzed,
//! beside the diagnostic text the callback is handed.
use std::cell::Cell;

thread_local! {
    static CURRENT: Cell<Option<usize>> = const { Cell::new(None) };
}

pub(super) struct Restore(Option<usize>);

impl Drop for Restore {
    fn drop(&mut self) {
        CURRENT.set(self.0);
    }
}

/// Only meaningful inside a recovered-program callback.
pub fn current_diagnostic_offset() -> Option<usize> {
    CURRENT.get()
}

/// Publish `offset` until the returned guard drops.
pub(super) fn scope(offset: Option<usize>) -> Restore {
    Restore(CURRENT.replace(offset))
}
