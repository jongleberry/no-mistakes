//! Shell, git, version-pin, ephemeral-port, and Terraform ops rule registrations.

use crate::{
    no_git_identity_mutation, no_raw_ephemeral_port, no_sparse_checkout, shellcheck_runner,
    terraform_iam_no_undocumented_wildcards, version_pin_consistency,
};
use no_mistakes_core::codebase::rules::rule_set::OpsInlineRules;

pub static RULES: OpsInlineRules = OpsInlineRules {
    shellcheck_validate: shellcheck_runner::validate_rule,
    shellcheck_diagnostics: shellcheck_runner::diagnostics_with_files_sources_and_snapshot,
    no_raw_ephemeral_port_validate: no_raw_ephemeral_port::validate_rule,
    no_raw_ephemeral_port_diagnostics: no_raw_ephemeral_port::diagnostics_with_files_and_sources,
    no_git_identity_mutation_validate: no_git_identity_mutation::validate_rule,
    no_git_identity_mutation_diagnostics: no_git_identity_mutation::diagnostics_prepared,
    no_sparse_checkout_validate: no_sparse_checkout::validate_rule,
    no_sparse_checkout_diagnostics: no_sparse_checkout::diagnostics_prepared,
    version_pin_consistency_validate: version_pin_consistency::validate_rule,
    version_pin_consistency_diagnostics:
        version_pin_consistency::diagnostics_with_files_and_sources,
    terraform_iam_diagnostics: terraform_iam_no_undocumented_wildcards::diagnostics_prepared,
};
