//! Names earlier steps may have written to `GITHUB_ENV`.

use super::target_env;
use crate::shell_commands::EnvWrite;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Default)]
pub(crate) struct ExportedEnv {
    names: FxHashSet<String>,
    unknown: bool,
}

impl ExportedEnv {
    pub(crate) fn invalidate(&self, env: &mut FxHashMap<String, String>) {
        if self.unknown {
            env.clear();
            target_env::invalidate_docker_targets(env);
            return;
        }
        for name in &self.names {
            target_env::invalidate(env, name);
        }
    }

    pub(crate) fn record(&mut self, writes: &[EnvWrite]) {
        for write in writes {
            self.unknown |= write.unknown;
            self.names.extend(write.names.iter().cloned());
        }
    }

    pub(crate) fn invalidate_docker_context(&mut self) {
        self.names.insert("DOCKER_CONTEXT".to_owned());
    }

    pub(crate) fn merge(&mut self, other: &Self) {
        self.unknown |= other.unknown;
        self.names.extend(other.names.iter().cloned());
    }
}
