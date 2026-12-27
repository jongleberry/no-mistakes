//! Names earlier steps may have written to `GITHUB_ENV`.

use super::target_env;
use crate::shell_commands::EnvWrite;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Default)]
pub(crate) struct ExportedEnv {
    names: FxHashSet<String>,
    unknown: bool,
    target_revision: u64,
    context_use_unknown: bool,
}

impl ExportedEnv {
    pub(crate) fn invalidate(&self, env: &mut FxHashMap<String, String>) {
        if self.unknown {
            env.clear();
            target_env::invalidate_exported_docker_targets(env, self.target_revision);
        } else {
            for name in &self.names {
                target_env::invalidate_exported(env, name, self.target_revision);
            }
        }
        if self.context_use_unknown {
            target_env::invalidate(env, "DOCKER_CONTEXT");
        }
    }

    pub(crate) fn record(&mut self, writes: &[EnvWrite]) {
        for write in writes {
            if write.unknown
                || write
                    .names
                    .iter()
                    .any(|name| target_env::docker_target_name(name))
            {
                self.target_revision += 1;
            }
            self.unknown |= write.unknown;
            self.names.extend(write.names.iter().cloned());
        }
    }

    pub(crate) fn invalidate_docker_context(&mut self) {
        self.context_use_unknown = true;
    }

    pub(crate) fn merge(&mut self, other: &Self) {
        self.unknown |= other.unknown;
        self.target_revision = self.target_revision.max(other.target_revision);
        self.context_use_unknown |= other.context_use_unknown;
        self.names.extend(other.names.iter().cloned());
    }
}
