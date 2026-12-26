//! Same-chain build success proofs.

use super::super::docker;
use super::local_images::built_keys;
use crate::shell_commands::Command;
use rustc_hash::FxHashMap;

pub(super) fn record_and_proof(
    fact: &docker::Fact,
    command: &Command,
    env: &FxHashMap<String, String>,
    expression_env: &FxHashMap<String, String>,
    proofs: &mut FxHashMap<String, Vec<std::ops::Range<usize>>>,
) {
    match fact {
        docker::Fact::Built {
            tags,
            target,
            uncertain_output: false,
        } => {
            if command.definitely_runs {
                if let Some(range) = &command.range {
                    for key in built_keys(tags, target, env, expression_env) {
                        proofs.entry(key).or_default().push(range.clone());
                    }
                }
            }
        }
        docker::Fact::Removed { .. } | docker::Fact::Pruned { .. } => proofs.clear(),
        _ => {}
    }
}
