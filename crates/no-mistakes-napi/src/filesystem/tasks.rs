use super::{
    acquire_planning_artifact_lock_impl, rename_no_replace_impl, unlock_planning_artifact_lock_impl,
};
use napi::{CleanupEnvHook, Env, Task};
use std::collections::HashMap;
use std::fs::File;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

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
        rename_no_replace_impl(&self.from, &self.to)
            .map_err(|error| napi::Error::from_reason(error.to_string()))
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
    hook: SendCleanupHook,
}

static PLANNING_ARTIFACT_LOCKS: OnceLock<Mutex<HashMap<u32, PlanningArtifactLock>>> =
    OnceLock::new();
static NEXT_PLANNING_ARTIFACT_LOCK: AtomicU32 = AtomicU32::new(1);

fn planning_artifact_locks() -> &'static Mutex<HashMap<u32, PlanningArtifactLock>> {
    PLANNING_ARTIFACT_LOCKS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cleanup_planning_artifact_lock(token: u32) {
    if let Ok(mut locks) = planning_artifact_locks().lock() {
        locks.remove(&token);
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
        acquire_planning_artifact_lock_impl(&self.path)
            .map_err(|error| napi::Error::from_reason(error.to_string()))
    }

    fn resolve(&mut self, env: Env, output: Self::Output) -> napi::Result<Self::JsValue> {
        let locks = planning_artifact_locks().lock().unwrap();
        loop {
            let token = NEXT_PLANNING_ARTIFACT_LOCK.fetch_add(1, Ordering::Relaxed);
            if token != 0 && !locks.contains_key(&token) {
                drop(locks);
                let hook = match env.add_env_cleanup_hook(token, cleanup_planning_artifact_lock) {
                    Ok(hook) => hook,
                    Err(error) => {
                        drop(output);
                        return Err(error);
                    }
                };
                planning_artifact_locks().lock().unwrap().insert(
                    token,
                    PlanningArtifactLock {
                        file: output,
                        hook: SendCleanupHook(hook),
                    },
                );
                return Ok(token);
            }
        }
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
        self.hook = Some(hook);
        unlock_planning_artifact_lock_impl(&file)
            .map_err(|error| napi::Error::from_reason(error.to_string()))?;
        Ok(())
    }

    fn resolve(&mut self, env: Env, output: Self::Output) -> napi::Result<Self::JsValue> {
        if let Some(hook) = self.hook.take() {
            let _ = env.remove_env_cleanup_hook(hook.0);
        }
        Ok(output)
    }
}
