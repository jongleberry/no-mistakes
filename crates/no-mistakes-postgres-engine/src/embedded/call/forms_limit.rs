//! One thread-local note that the SQL forms limit was hit.
//!
//! Variant multiplication fails closed in several layers (helper program
//! execution, hole splicing), each deep inside a call tree that reports only
//! `None` outward. The note lets the outermost synchronous boundary of one
//! executor call's completion tell "too many forms" apart from genuinely
//! dynamic SQL, without changing every intermediate signature. Execution and
//! completion are synchronous on one thread, so the note never crosses tasks:
//! each boundary clears it before starting and reads it when finished.

use std::cell::Cell;

thread_local! {
    static HIT: Cell<bool> = const { Cell::new(false) };
}

/// Records that the forms limit rejected a computation in this thread.
pub(crate) fn note() {
    HIT.with(|hit| hit.set(true));
}

/// `len > limit`, noting the limit when it holds. Cap checks inside the
/// multiplication machinery report through this one comparison.
pub(crate) fn over(len: usize, limit: usize) -> bool {
    if len > limit {
        note();
        return true;
    }
    false
}

/// Whether the limit was hit since the last [`clear`]. Does not reset.
pub fn hit() -> bool {
    HIT.with(Cell::get)
}

/// Re-arms the note. Propagated replays set it again with [`set`](fn@set).
pub fn clear() {
    HIT.with(|hit| hit.set(false));
}

/// Marks the limit hit, for a cached failure replaying into a new completion.
pub fn set() {
    note();
}

/// Runs one variable-binding computation and reports whether the limit was
/// hit inside it, restoring any earlier note so an enclosing scope is not
/// clobbered. The hit is stored on the binding, so a later executor call that
/// reads the variable can re-note it inside its own resolution boundary.
pub(crate) fn capture<T>(compute: impl FnOnce() -> T) -> (T, bool) {
    let prior = hit();
    clear();
    let value = compute();
    let hit = hit();
    if prior {
        set();
    }
    (value, hit)
}
