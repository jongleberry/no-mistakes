//! Count actual allocation requests only on the observing unit-test thread.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static COUNT: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}

struct ObservedSystem;

#[global_allocator]
static ALLOCATOR: ObservedSystem = ObservedSystem;

fn allocated(pointer: *mut u8, bytes: usize) {
    if !pointer.is_null() {
        let _ = COUNT.try_with(|count| {
            if let Some((allocations, total)) = count.get() {
                count.set(Some((allocations + 1, total + bytes)));
            }
        });
    }
}

// SAFETY: every operation forwards the original pointer/layout to System.
unsafe impl GlobalAlloc for ObservedSystem {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller supplies a valid nonzero allocation layout, forwarded unchanged to System.
        let pointer = unsafe { System.alloc(layout) };
        allocated(pointer, layout.size());
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller supplies a valid nonzero allocation layout, forwarded unchanged to System.
        let pointer = unsafe { System.alloc_zeroed(layout) };
        allocated(pointer, layout.size());
        pointer
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller supplies a live System allocation, its layout, and a valid new size.
        let pointer = unsafe { System.realloc(pointer, layout, size) };
        allocated(pointer, size);
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: the caller supplies a live System allocation and the layout used to allocate it.
        unsafe { System.dealloc(pointer, layout) };
    }
}

pub(crate) fn observe<T>(run: impl FnOnce() -> T) -> (T, usize) {
    let (result, (allocations, _)) = observe_all(run);
    (result, allocations)
}

pub(crate) fn observe_bytes<T>(run: impl FnOnce() -> T) -> (T, usize) {
    let (result, (_, bytes)) = observe_all(run);
    (result, bytes)
}

fn observe_all<T>(run: impl FnOnce() -> T) -> (T, (usize, usize)) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            COUNT.set(None);
        }
    }
    assert!(
        COUNT.replace(Some((0, 0))).is_none(),
        "nested allocation observation"
    );
    let reset = Reset;
    let result = run();
    let count = COUNT.take().unwrap();
    drop(reset);
    (result, count)
}
