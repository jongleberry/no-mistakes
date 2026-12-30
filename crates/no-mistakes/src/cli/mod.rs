pub(crate) mod compact_json;
mod existing_root;
mod incomplete;
mod json_write;
pub mod output_format;
mod root_arguments;
pub mod traversal;

pub use compact_json::{
    encode_compact_json_value, print_compact_json, to_compact_json_string, write_compact_json,
    COMPACT_JSON_VERSION,
};
pub use existing_root::ensure_root_directory;
pub use incomplete::warn_incomplete_files;
pub use json_write::json_value;
pub use json_write::{json_pretty, json_string, print_json, yaml_string};
pub use output_format::{resolve_compact_format, resolve_format, CompactJsonFormat, Format};
pub use root_arguments::{checked_root_relative_spellings, with_root_relative_spellings};
pub(crate) use root_arguments::{checked_spellings, RootKind};
pub use traversal::{edge_view, TraversableEdge};
pub(crate) use traversal::{
    prepared_edge_view, prepared_related_view, project_relationship_edge, related_edge_view,
};

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Resolve edge traversal depth for commands that optionally start from roots.
///
/// With no roots, `None` means the full edge list. With roots and no explicit
/// depth, the default is direct edges only (`Some(1)`).
pub fn root_scoped_edge_depth<T>(roots: &[T], depth: Option<usize>) -> Option<usize> {
    if roots.is_empty() {
        depth
    } else {
        Some(depth.unwrap_or(1))
    }
}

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

/// Builds the global pool on the first successful attempt and never resizes it.
///
/// Returns a warning when this call's resolved count differs from the recorded
/// size. A successful first install records that count and does not warn.
pub fn init_rayon_threads(args: JobsArg) -> anyhow::Result<Option<JobsPoolWarning>> {
    let environment = std::env::var("RAYON_NUM_THREADS").ok();
    let requested = rayon_thread_count(args, environment.as_deref());
    let recorded = match RECORDED_RAYON_THREADS.get().copied() {
        Some(count) => count,
        None => {
            let _guard = INIT_RAYON_LOCK
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match RECORDED_RAYON_THREADS.get().copied() {
                Some(count) => count,
                None => {
                    let count = install_global_pool(requested)?;
                    no_mistakes_postgres_sql::source::record_global_rayon_threads(count);
                    let _ = RECORDED_RAYON_THREADS.set(count);
                    count
                }
            }
        }
    };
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

fn install_global_pool_with(
    requested: usize,
    build: impl FnOnce(usize) -> Result<(), rayon::ThreadPoolBuildError>,
    query_global: impl FnOnce() -> anyhow::Result<usize>,
) -> anyhow::Result<usize> {
    match build(requested) {
        Ok(()) => Ok(requested),
        Err(error) if std::error::Error::source(&error).is_some() => Err(anyhow::anyhow!(
            "failed to initialize analysis worker pool ({requested} threads): {error}"
        )),
        Err(_) => query_global(),
    }
}

fn global_pool_size(query: fn() -> usize) -> anyhow::Result<usize> {
    // A caller may be inside a local Rayon pool. Only a fresh OS thread queries
    // the global pool; failures unwind before RECORDED_RAYON_THREADS is set.
    let handle = std::thread::Builder::new()
        .name("no-mistakes-global-pool".to_string())
        .spawn(query)
        .map_err(|error| anyhow::anyhow!("failed to query global Rayon pool size: {error}"))?;
    Ok(handle
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
}

fn install_global_pool(requested: usize) -> anyhow::Result<usize> {
    install_global_pool_with(
        requested,
        |count| no_mistakes_invocation::stack::rayon_pool_builder(count).build_global(),
        || global_pool_size(rayon::current_num_threads),
    )
}

pub fn resolve_root(root: &Path, cwd: &Path) -> PathBuf {
    if root.is_absolute() {
        root.to_path_buf()
    } else if root == Path::new(".") {
        cwd.to_path_buf()
    } else {
        cwd.join(root)
    }
}

pub fn resolve_optional_root(root: Option<&Path>, cwd: &Path) -> PathBuf {
    root.map(|root| resolve_root(root, cwd))
        .unwrap_or_else(|| cwd.to_path_buf())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
