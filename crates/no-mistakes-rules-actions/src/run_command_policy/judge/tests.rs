pub(super) use super::{scan_script_with_env, EnvState};
pub(super) use crate::run_command_policy::options::tests::{compile_yaml, default_policy};

pub(in crate::run_command_policy) fn scan_script(
    script: &str,
    compiled: &super::CompiledOptions,
) -> Vec<super::Hit> {
    scan_script_with_env(script, compiled, &EnvState::default())
}
