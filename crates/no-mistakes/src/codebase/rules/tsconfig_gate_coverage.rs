//! Ensure every tracked TypeScript project is registered in CI and local checks.
//!
//! The rule deliberately recognizes only a small, static command grammar. It
//! reports missing registrations instead of guessing through shell indirection
//! or expressions, so its results remain deterministic and actionable.

pub(in crate::codebase::rules) use no_mistakes_rules_tsconfig_gate::application;
use no_mistakes_rules_tsconfig_gate::{command_scan, no_check, workflow};
pub use no_mistakes_rules_tsconfig_gate::{is_tsconfig_path, ProjectSourceInputs, RULE_ID};

use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::codebase::ci_workflows::ParsedWorkflowSet;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::schema::{CheckFileArgs, NoMistakesConfig};
use anyhow::Result;
use application::{
    local_typechecked_projects_from_commands, scan_application, tracked_tsconfigs, Options,
};
use no_check::{non_enforcing_tsconfigs, NoCheckSources};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use workflow::{ci_typechecked_projects_with_local_actions, workflow_load_findings};

struct StoreNoCheckSources<'a>(&'a SourceStore);

impl no_mistakes_rule_kernel::source_access::RuleSources for StoreNoCheckSources<'_> {
    fn read_path(&self, path: &Path) -> std::result::Result<std::sync::Arc<str>, std::sync::Arc<std::io::Error>> {
        self.0.read_path(path)
    }

    fn read_source_path(&self, path: &Path) -> std::result::Result<std::sync::Arc<str>, std::sync::Arc<std::io::Error>> {
        self.0.read_source_path(path)
    }
}

impl NoCheckSources for StoreNoCheckSources<'_> {
    fn contains_normalized_path(&self, normalized_path: &Path) -> bool {
        self.0
            .inventory()
            .id_for_normalized_path(normalized_path)
            .is_some()
    }
}

/// Request-owned inputs supplied by the aggregate check runner.
///
/// `tracked_paths` is intentionally an inventory, rather than a
/// [`crate::codebase::ts_resolver::TsConfigCatalog`]: compiler helper configs
/// such as `tsconfig.tools.json` are part of this policy even when they do not
/// own imports for ordinary codebase resolution.
pub(crate) struct PreparedInputs<'a> {
    pub(crate) tracked_paths: &'a [PathBuf],
    pub(crate) workflows: &'a ParsedWorkflowSet,
    pub(crate) project_source_inputs: &'a ProjectSourceInputs,
    /// The owner of all rule source reads, including workflow documents and
    /// effective `compilerOptions.noCheck` resolution for tracked tsconfigs.
    pub(crate) sources: &'a crate::codebase::ts_source::SourceStore,
    /// The loaded config path, used for configuration diagnostics and
    /// suppressions. `None` renders as the conventional `.no-mistakes.yml`.
    pub(crate) config_path: Option<&'a Path>,
}

/// Run the rule with request-prepared tracked paths and workflow documents.
///
/// The check runner is responsible for invoking this only when the rule is
/// configured and for supplying a source-store-backed [`ParsedWorkflowSet`].
pub(crate) fn check_with_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    prepared: PreparedInputs<'_>,
) -> Result<Vec<RuleFinding>> {
    let tracked = tracked_tsconfigs(root, prepared.tracked_paths);
    let no_check_sources = StoreNoCheckSources(prepared.sources);
    let non_enforcing = non_enforcing_tsconfigs(root, &tracked, &no_check_sources);
    let local_actions =
        workflow::local_actions::catalog(root, prepared.tracked_paths, prepared.sources);
    let ci_projects = ci_typechecked_projects_with_local_actions(
        root,
        prepared.workflows,
        &tracked,
        prepared.tracked_paths,
        prepared.project_source_inputs,
        &local_actions,
    );
    let local_projects = local_typechecked_projects_from_commands(
        config
            .checks
            .commands
            .iter()
            .filter(|entry| entry.always && entry.file_args == CheckFileArgs::None)
            .map(|entry| entry.command.as_slice()),
    );
    let config_file = config_file(root, prepared.config_path);
    let workflow_errors = workflow_load_findings(prepared.workflows);
    let workflow_complete = workflow_errors.is_empty();

    let all: Result<Vec<Vec<RuleFinding>>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| {
            let opts: Options = rule.try_rule_options()?;
            let paths = tracked
                .iter()
                .map(|candidate| crate::config::resolve(root, Path::new(candidate)))
                .collect::<Vec<_>>();
            let candidates = super::selected_rule_files_with_sources(
                root,
                config,
                rule,
                &paths,
                prepared.sources,
            )?;
            let candidates = candidates
                .iter()
                .map(|path| relative_slash_path(root, path))
                .collect::<BTreeSet<_>>();
            let audit = super::allow_audit::AllowAudit::new_files(
                root,
                config,
                rule,
                Some(prepared.sources),
                "allowProjects",
                opts.allow_projects.len(),
            );
            let mut findings = scan_application(
                &opts,
                &tracked,
                &candidates,
                no_mistakes_rules_tsconfig_gate::application::GateRegistrations {
                    ci_projects: &ci_projects,
                    local_projects: &local_projects,
                    non_enforcing: &non_enforcing,
                },
                &config_file,
                &audit.usage,
            );
            findings.extend(audit.finish_files(
                |index| workflow_complete && {
                    opts.allow_projects
                        .keys()
                        .nth(index)
                        .and_then(|path| command_scan::normalize_repo_relative(path))
                        .is_some_and(|path| {
                            is_tsconfig_path(&path)
                                && !opts.allow_projects.values().nth(index).is_some_and(|reason| {
                                    reason.trim().is_empty()
                                })
                                && candidates.contains(&path)
                        })
                },
                |index| {
                    command_scan::normalize_repo_relative(opts.allow_projects.keys().nth(index).unwrap())
                        .unwrap_or_default()
                },
                |index| opts.allow_projects.keys().nth(index).unwrap().clone(),
            ));
            diagnostics::annotate(root, config, rule, prepared.sources, &mut findings);
            Ok(findings)
        })
        .collect();
    let mut findings = all?.into_iter().flatten().collect::<Vec<_>>();
    findings.extend(workflow_errors);
    super::sort_findings(&mut findings);
    Ok(findings)
}

mod diagnostics;
mod prepare;
use diagnostics::config_file;

pub use prepare::prepare_project_source_inputs;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
