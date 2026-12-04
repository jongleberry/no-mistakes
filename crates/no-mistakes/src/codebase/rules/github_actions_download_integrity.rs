use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_rules_actions::download_integrity::RULE_ID;
use no_mistakes_rules_actions::download_integrity::{
    check_shell, check_workflow, gha_kind, Policy,
};
pub(super) use no_mistakes_rules_actions::download_integrity::{compile_hosts, words, Options};

mod effort;
pub use effort::{check, diagnostics_with_files_and_sources};
pub(crate) use effort::{check_with_files, check_with_snapshot};

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod effort_tests;
