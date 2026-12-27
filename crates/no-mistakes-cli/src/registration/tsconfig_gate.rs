use anyhow::Result;
use no_mistakes_core::codebase::rules::tsconfig_gate_coverage::{
    host_annotate, host_config_file, host_missing_file_findings, host_selected_rule_files,
    host_sort_findings, PreparedInputs, TsconfigGateHooks, RULE_ID,
};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::schema::{CheckFileArgs, NoMistakesConfig, RuleDef};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_tsconfig_gate::application::{scan_application, tracked_tsconfigs, Options};
use no_mistakes_rules_tsconfig_gate::command_scan;
use no_mistakes_rules_tsconfig_gate::no_check::{project_facts, NoCheckSources};
use no_mistakes_rules_tsconfig_gate::workflow::{ci_with_references, workflow_load_findings};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

struct StoreNoCheckSources<'a>(&'a SourceStore);

impl no_mistakes_rule_kernel::source_access::RuleSources for StoreNoCheckSources<'_> {
    fn read_path(
        &self,
        path: &Path,
    ) -> std::result::Result<std::sync::Arc<str>, std::sync::Arc<std::io::Error>> {
        self.0.read_path(path)
    }

    fn read_source_path(
        &self,
        path: &Path,
    ) -> std::result::Result<std::sync::Arc<str>, std::sync::Arc<std::io::Error>> {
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

pub(crate) struct Gate;

impl TsconfigGateHooks for Gate {
    fn is_tsconfig_path(&self, path: &str) -> bool {
        no_mistakes_rules_tsconfig_gate::is_tsconfig_path(path)
    }

    fn tracked_tsconfigs(&self, root: &Path, tracked_paths: &[PathBuf]) -> Vec<String> {
        tracked_tsconfigs(root, tracked_paths).into_iter().collect()
    }

    fn validate_options(&self, rule: &RuleDef) -> Result<()> {
        let _: Options = rule.strict_rule_options()?;
        Ok(())
    }

    fn check_with_prepared(
        &self,
        root: &Path,
        config: &NoMistakesConfig,
        prepared: PreparedInputs<'_>,
    ) -> Result<Vec<RuleFinding>> {
        let tracked = tracked_tsconfigs(root, prepared.tracked_paths);
        let no_check_sources = StoreNoCheckSources(prepared.sources);
        let (non_enforcing, references) = project_facts(root, &tracked, &no_check_sources);
        let (ci_projects, uncertain) = ci_with_references(
            root,
            prepared.workflows,
            &tracked,
            prepared.tracked_paths,
            prepared.project_source_inputs,
            &references,
            prepared.sources,
        );
        let local_projects = config
            .checks
            .commands
            .iter()
            .filter(|entry| entry.always && entry.file_args == CheckFileArgs::None)
            .flat_map(|entry| {
                command_scan::scan_argv_with_references(&entry.command, ".", Some(&references))
            })
            .collect();
        let config_file = host_config_file(root, prepared.config_path);
        let workflow_errors = workflow_load_findings(prepared.workflows);

        let all: Result<Vec<Vec<RuleFinding>>> = config
            .rule_applications(RULE_ID)
            .into_par_iter()
            .map(|rule| {
                let opts: Options = rule.try_rule_options()?;
                let paths = tracked
                    .iter()
                    .map(|candidate| no_mistakes_core::config::resolve(root, Path::new(candidate)))
                    .collect::<Vec<_>>();
                let candidates =
                    host_selected_rule_files(root, config, rule, &paths, prepared.sources)?;
                let candidates = candidates
                    .iter()
                    .map(|path| relative_slash_path(root, path))
                    .collect::<BTreeSet<_>>();
                let mut findings = scan_application(
                    &opts,
                    &tracked,
                    &candidates,
                    &ci_projects,
                    &local_projects,
                    &non_enforcing,
                    &config_file,
                );
                for finding in &mut findings {
                    if finding.target.as_deref() == Some("ci-typecheck") && uncertain.contains(&finding.file) {
                        finding.target = Some("unanalyzable".into());
                        finding.message = format!("{}: cannot verify CI typecheck registration because a sourced script may affect the check; make the script and its effects static or run the check in an independent job", finding.file);
                    }
                }
                findings.retain(|finding| {
                    !finding.message.starts_with("stale allowProjects entry")
                        || finding
                            .target
                            .as_ref()
                            .is_some_and(|path| candidates.contains(path))
                });
                host_annotate(
                    root,
                    config,
                    rule,
                    prepared.sources,
                    &config_file,
                    &mut findings,
                );
                findings.extend(host_missing_file_findings(
                    root,
                    config,
                    rule,
                    prepared.sources,
                    "allowProjects",
                    opts.allow_projects.keys().map(|key| {
                        (
                            command_scan::normalize_repo_relative(key).unwrap_or_default(),
                            key.clone(),
                        )
                    }),
                ));
                Ok(findings)
            })
            .collect();
        let mut findings = all?.into_iter().flatten().collect::<Vec<_>>();
        findings.extend(workflow_errors);
        host_sort_findings(&mut findings);
        Ok(findings)
    }
}

pub(crate) static RULE: Gate = Gate;
