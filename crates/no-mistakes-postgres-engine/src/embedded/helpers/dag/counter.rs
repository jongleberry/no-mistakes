use std::cell::Cell;

thread_local! {
    pub(super) static VISITS: Cell<Option<usize>> = const { Cell::new(None) };
}

pub(super) fn visit() {
    if let Some(n) = VISITS.get() {
        // Allow 32 full passes over 31 containers, including two helper frames.
        assert!(n < 32 * 31, "expanded shared arguments by path");
        VISITS.set(Some(n + 1));
    }
}
