use super::{
    acquire_planning_artifact_lock_impl, rename_no_replace_impl, unlock_planning_artifact_lock_impl,
};
use napi::{CleanupEnvHook, Env, Task};
use std::collections::HashMap;
use std::fs::File;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

fn io_error_to_napi(error: std::io::Error) -> napi::Error {
    napi::Error::from_reason(error.to_string())
}

pub struct RenameNoReplaceTask {
    from: PathBuf,
    to: PathBuf,
}

impl RenameNoReplaceTask {
    pub(crate) fn new(from: PathBuf, to: PathBuf) -> Self {
        Self { from, to }
    }
}

impl Task for RenameNoReplaceTask {
    type Output = bool;
    type JsValue = bool;

    fn compute(&mut self) -> napi::Result<Self::Output> {
        rename_no_replace_impl(&self.from, &self.to).map_err(io_error_to_napi)
    }

    fn resolve(&mut self, _env: Env, output: Self::Output) -> napi::Result<Self::JsValue> {
        Ok(output)
    }
}

struct SendCleanupHook(CleanupEnvHook<u32>);

// SAFETY: the hook pointer is only registered and removed on the Env's JS thread.
unsafe impl Send for SendCleanupHook {}

struct PlanningArtifactLock {
    file: File,
    hook: Option<SendCleanupHook>,
}

static PLANNING_ARTIFACT_LOCKS: OnceLock<Mutex<HashMap<u32, PlanningArtifactLock>>> =
    OnceLock::new();
static NEXT_PLANNING_ARTIFACT_LOCK: AtomicU32 = AtomicU32::new(1);

fn planning_artifact_locks() -> &'static Mutex<HashMap<u32, PlanningArtifactLock>> {
    PLANNING_ARTIFACT_LOCKS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn next_available_token(counter: &AtomicU32, is_in_use: impl Fn(u32) -> bool) -> u32 {
    loop {
        let token = counter.fetch_add(1, Ordering::Relaxed);
        if token != 0 && !is_in_use(token) {
            return token;
        }
    }
}

fn allocate_planning_artifact_lock_token() -> u32 {
    let locks = planning_artifact_locks().lock().unwrap();
    next_available_token(&NEXT_PLANNING_ARTIFACT_LOCK, |token| {
        locks.contains_key(&token)
    })
}

fn insert_planning_artifact_lock(token: u32, file: File, hook: Option<SendCleanupHook>) {
    planning_artifact_locks()
        .lock()
        .unwrap()
        .insert(token, PlanningArtifactLock { file, hook });
}

pub(super) fn register_lock<H: Into<Option<CleanupEnvHook<u32>>>>(
    file: File,
    add_hook: impl FnOnce(u32) -> napi::Result<H>,
) -> napi::Result<u32> {
    let token = allocate_planning_artifact_lock_token();
    let hook = match add_hook(token) {
        Ok(hook) => hook.into().map(SendCleanupHook),
        Err(error) => {
            // A child may still hold a copy of the descriptor before exec.
            let _ = unlock_planning_artifact_lock_impl(&file);
            return Err(error);
        }
    };
    insert_planning_artifact_lock(token, file, hook);
    Ok(token)
}

pub(super) fn cleanup_lock(token: u32) {
    let lock = planning_artifact_locks()
        .lock()
        .ok()
        .and_then(|mut locks| locks.remove(&token));
    if let Some(lock) = lock {
        let _ = unlock_planning_artifact_lock_impl(&lock.file);
    }
}

pub struct AcquirePlanningArtifactLockTask {
    path: PathBuf,
}

impl AcquirePlanningArtifactLockTask {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl Task for AcquirePlanningArtifactLockTask {
    type Output = File;
    type JsValue = u32;

    fn compute(&mut self) -> napi::Result<Self::Output> {
        acquire_planning_artifact_lock_impl(&self.path).map_err(io_error_to_napi)
    }

    fn resolve(&mut self, env: Env, output: Self::Output) -> napi::Result<Self::JsValue> {
        register_lock(output, |t| env.add_env_cleanup_hook(t, cleanup_lock))
    }
}

pub struct ReleasePlanningArtifactLockTask {
    token: u32,
    hook: Option<SendCleanupHook>,
}

impl ReleasePlanningArtifactLockTask {
    pub(crate) fn new(token: u32) -> Self {
        Self { token, hook: None }
    }
}

impl Task for ReleasePlanningArtifactLockTask {
    type Output = ();
    type JsValue = ();

    fn compute(&mut self) -> napi::Result<Self::Output> {
        let PlanningArtifactLock { file, hook } = planning_artifact_locks()
            .lock()
            .unwrap()
            .remove(&self.token)
            .ok_or_else(|| napi::Error::from_reason("unknown planning artifact lock"))?;
        self.hook = hook;
        unlock_planning_artifact_lock_impl(&file).map_err(io_error_to_napi)?;
        Ok(())
    }

    fn resolve(&mut self, _env: Env, output: Self::Output) -> napi::Result<Self::JsValue> {
        if let Some(hook) = self.hook.take() {
            let _ = _env.remove_env_cleanup_hook(hook.0);
        }
        Ok(output)
    }
}
