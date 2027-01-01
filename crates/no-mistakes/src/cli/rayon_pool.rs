use std::any::Any;
use std::sync::{Mutex, OnceLock};

#[derive(clap::Args, Debug, Clone, Copy, Default)]
pub struct JobsArg {
    #[arg(
        short = 'j',
        long = "jobs",
        value_name = "N",
        default_value_t = 0,
        global = true
    )]
    pub jobs: usize,
}

static RECORDED_RAYON_THREADS: OnceLock<usize> = OnceLock::new();
static FAILED_RAYON_INIT: OnceLock<String> = OnceLock::new();
static INIT_RAYON_LOCK: Mutex<()> = Mutex::new(());

/// Warning when a later request cannot resize the process-wide Rayon pool.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobsPoolWarning {
    pub code: &'static str,
    pub message: String,
    pub requested_jobs: usize,
    pub effective_jobs: usize,
}

enum InstallError {
    Build(String),
    Query(anyhow::Error),
}

/// Builds the global pool on the first successful attempt and never resizes it.
///
/// Returns a warning when this call's resolved count differs from the recorded
/// size. A failed build is remembered so later calls return the same error
/// instead of querying an uninitialized Rayon pool.
pub fn init_rayon_threads(args: JobsArg) -> anyhow::Result<Option<JobsPoolWarning>> {
    init_rayon_threads_with_builder(args, |count| {
        no_mistakes_invocation::stack::rayon_pool_builder(count).build_global()
    })
}

fn init_rayon_threads_with_builder(
    args: JobsArg,
    build: impl FnOnce(usize) -> Result<(), rayon::ThreadPoolBuildError>,
) -> anyhow::Result<Option<JobsPoolWarning>> {
    let environment = std::env::var("RAYON_NUM_THREADS").ok();
    let requested = rayon_thread_count(args, environment.as_deref());
    let recorded = resolve_global_pool(requested, build, || {
        global_pool_size(rayon::current_num_threads)
    })?;
    Ok(jobs_pool_mismatch(requested, Some(recorded)))
}

pub fn init_rayon_threads_if_requested(
    jobs: Option<usize>,
) -> anyhow::Result<Option<JobsPoolWarning>> {
    init_rayon_threads(JobsArg {
        jobs: jobs.unwrap_or(0),
    })
}

pub fn rayon_thread_count(args: JobsArg, raw_threads: Option<&str>) -> usize {
    if args.jobs > 0 {
        return args.jobs;
    }
    raw_threads
        .and_then(|raw| raw.parse::<usize>().ok())
        .filter(|count| *count > 0)
        .unwrap_or_else(num_cpus::get)
}

/// `None` means this resolution is the initializing call, which does not warn.
pub fn jobs_pool_mismatch(requested: usize, recorded: Option<usize>) -> Option<JobsPoolWarning> {
    let effective = recorded.filter(|effective| *effective != requested)?;
    Some(JobsPoolWarning {
        code: "rayon-pool-size",
        message: format!(
            "resolved {requested} Rayon workers but the process pool has {effective} and cannot be resized"
        ),
        requested_jobs: requested,
        effective_jobs: effective,
    })
}

pub fn attach_jobs_pool_warning(json: String, warning: Option<JobsPoolWarning>) -> String {
    let Some(warning) = warning else {
        return json;
    };
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&json) else {
        return json;
    };
    let Some(object) = value.as_object_mut() else {
        return json;
    };
    object.insert(
        "jobsPoolWarning".to_string(),
        serde_json::to_value(warning).expect("jobs pool warning serializes"),
    );
    value.to_string()
}

fn cached_global_pool() -> Option<anyhow::Result<usize>> {
    if let Some(count) = RECORDED_RAYON_THREADS.get().copied() {
        return Some(Ok(count));
    }
    FAILED_RAYON_INIT
        .get()
        .map(|message| Err(anyhow::anyhow!("{message}")))
}

fn resolve_global_pool(
    requested: usize,
    build: impl FnOnce(usize) -> Result<(), rayon::ThreadPoolBuildError>,
    query_global: impl FnOnce() -> anyhow::Result<usize>,
) -> anyhow::Result<usize> {
    if let Some(cached) = cached_global_pool() {
        return cached;
    }
    let _guard = INIT_RAYON_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    cached_global_pool().unwrap_or_else(|| {
        match install_global_pool_with(requested, build, query_global) {
            Ok(count) => {
                no_mistakes_postgres_sql::source::record_global_rayon_threads(count);
                let _ = RECORDED_RAYON_THREADS.set(count);
                Ok(count)
            }
            Err(InstallError::Build(message)) => {
                let _ = FAILED_RAYON_INIT.set(message.clone());
                Err(anyhow::anyhow!("{message}"))
            }
            Err(InstallError::Query(error)) => Err(error),
        }
    })
}

fn install_global_pool_with(
    requested: usize,
    build: impl FnOnce(usize) -> Result<(), rayon::ThreadPoolBuildError>,
    query_global: impl FnOnce() -> anyhow::Result<usize>,
) -> Result<usize, InstallError> {
    match build(requested) {
        Ok(()) => Ok(requested),
        Err(error) if std::error::Error::source(&error).is_some() => Err(InstallError::Build(
            format!("failed to initialize analysis worker pool ({requested} threads): {error}"),
        )),
        Err(_) => query_global().map_err(InstallError::Query),
    }
}

fn global_pool_size(query: fn() -> usize) -> anyhow::Result<usize> {
    // A caller may be inside a local Rayon pool. Only a fresh OS thread queries
    // the global pool; failures return an error before RECORDED_RAYON_THREADS is set.
    let handle = std::thread::Builder::new()
        .name("no-mistakes-global-pool".to_string())
        .spawn(query)
        .map_err(|error| anyhow::anyhow!("failed to query global Rayon pool size: {error}"))?;
    handle.join().map_err(|panic| {
        anyhow::anyhow!(
            "failed to query global Rayon pool size: {}",
            panic_message(panic.as_ref())
        )
    })
}

fn panic_message(payload: &(dyn Any + Send)) -> &str {
    if let Some(message) = payload.downcast_ref::<&str>() {
        message
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message
    } else {
        "thread panicked"
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod failure_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
