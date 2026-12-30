//! Shared 32 MiB thread stack policy for threads that parse or walk source.
use std::cell::Cell;

/// Stack size (32 MiB) for analysis entry threads and Rayon worker pools.
pub const ANALYSIS_STACK_SIZE: usize = 32 * 1024 * 1024;

thread_local! {
    static ON_ANALYSIS_STACK: Cell<bool> = const { Cell::new(false) };
}

/// Resolve the analysis stack size from `RUST_MIN_STACK`, never shrinking below 32 MiB.
pub fn analysis_stack_size() -> usize {
    let raw = std::env::var("RUST_MIN_STACK").ok();
    resolve_stack_size(raw.as_deref())
}

fn resolve_stack_size(raw: Option<&str>) -> usize {
    raw.and_then(|value| value.parse::<usize>().ok())
        .map_or(ANALYSIS_STACK_SIZE, |bytes| bytes.max(ANALYSIS_STACK_SIZE))
}

fn on_analysis_stack() -> bool {
    ON_ANALYSIS_STACK.get()
}

fn mark_on_analysis_stack() {
    ON_ANALYSIS_STACK.set(true);
}

/// Run `work` on a thread carrying at least [`ANALYSIS_STACK_SIZE`] bytes of stack.
///
/// Re-entrant calls and calls already executing on a configured Rayon worker run inline.
pub fn run_with_analysis_stack<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    if on_analysis_stack() {
        return work();
    }
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("no-mistakes-analysis".to_string())
            .stack_size(analysis_stack_size())
            .spawn_scoped(scope, || {
                mark_on_analysis_stack();
                work()
            })
            .expect("spawn analysis worker thread")
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

/// Build a Rayon pool whose workers carry at least [`ANALYSIS_STACK_SIZE`] bytes of stack.
pub fn rayon_pool_builder(threads: usize) -> rayon::ThreadPoolBuilder {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .stack_size(analysis_stack_size())
        .start_handler(|_| mark_on_analysis_stack())
}

#[cfg(test)]
mod tests;
