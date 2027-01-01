use std::sync::OnceLock;

/// Integration-matrix work is independent but heavy enough that unlimited fanout
/// would punish shared machines. Cap one matrix at four worker threads.
pub(crate) fn worker_pool() -> &'static rayon::ThreadPool {
    static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
    POOL.get_or_init(|| {
        let threads = std::thread::available_parallelism()
            .map_or(2, usize::from)
            .clamp(2, 4);
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|index| format!("cli-matrix-{index}"))
            .build()
            .expect("CLI matrix thread pool")
    })
}
