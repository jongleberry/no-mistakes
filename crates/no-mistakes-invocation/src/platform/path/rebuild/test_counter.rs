use std::cell::Cell;

thread_local! {
    /// Paths rebuilt on this thread.
    pub(in crate::platform::path) static REBUILDS: Cell<usize> = const { Cell::new(0) };
}

pub(super) fn record_rebuild() {
    REBUILDS.set(REBUILDS.get() + 1);
}
