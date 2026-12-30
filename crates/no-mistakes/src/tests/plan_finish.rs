mod cargo_merge;
mod execution_file;

use super::{GroupedExecutionTarget, PlanIncompleteness, PlanIncompletenessKind, TestPlan};
use no_mistakes::codebase::test_discovery::TestExecutionTarget;
use std::collections::BTreeMap;

pub(super) fn unresolved_cargo_target(file: &str) -> super::Warning {
    let message = format!("No unambiguous enabled Cargo test target could be established from visible manifests for `{}`; no execution command was generated. Check its owning Cargo.toml and target entrypoints; shared source directories and disabled targets do not establish ownership.", file);
    super::Warning {
        r#type: "cargo-target-unresolved".into(),
        message,
        file: file.to_owned(),
        line: None,
    }
}

impl TestPlan {
    pub(super) fn warn_unresolved_cargo_targets(&mut self) {
        for test in &self.selected_tests {
            if test.test_file.ends_with(".rs")
                && test.targets.is_empty()
                && !self.warnings.iter().any(|warning| {
                    warning.r#type == "cargo-target-unresolved" && warning.file == test.test_file
                })
            {
                self.warnings.push(unresolved_cargo_target(&test.test_file));
            }
        }
    }

    #[doc(hidden)]
    pub fn finish(&mut self, include_comment: bool, prefixes: &[String]) {
        self.finish_with_files(include_comment.then(Default::default), prefixes);
    }

    pub(super) fn finish_with_files(
        &mut self,
        comment: Option<super::WarningFiles>,
        prefixes: &[String],
    ) {
        self.warn_unresolved_cargo_targets();
        for test in &mut self.selected_tests {
            retain_specific_manifest_reasons(&mut test.reasons);
        }
        self.incomplete = dependency_baseline_incomplete(&self.warnings);
        self.execution_targets = grouped_execution_targets(&self.selected_tests, prefixes);
        if let Some(files) = comment {
            self.comment = Some(super::comment_render::markdown_with_files(self, files));
        }
    }
}

/// A package seed can reach a reader through the manifest itself. In that
/// case its explanation already includes the entire ordinary graph path.
/// Keep independent reader paths and every package-specific explanation.
fn retain_specific_manifest_reasons(reasons: &mut Vec<super::ImpactReason>) {
    use no_mistakes::codebase::dependencies::graph::EdgeKind;
    if reasons.len() < 2 {
        return;
    }
    let dependency = super::plan::impact_reason_label(EdgeKind::PackageDependency);
    let covered: std::collections::HashSet<_> = reasons
        .iter()
        .filter_map(|reason| {
            let [_, manifest, ..] = reason.path.as_slice() else {
                return None;
            };
            let (edge, via) = reason.via.split_first()?;
            (edge == dependency && manifest.as_str() == reason.changed_file)
                .then(|| (reason.path[1..].to_vec(), via.to_vec()))
        })
        .collect();
    if !covered.is_empty() {
        reasons.retain(|reason| {
            reason.path.first().map(|node| node.as_str()) != Some(reason.changed_file.as_str())
                || !covered.contains(&(reason.path.clone(), reason.via.clone()))
        });
    }
}

/// Missing baselines share one incompleteness kind. Swift and .NET warnings
/// name different files than package manifests and JavaScript lockfiles, but
/// the condition is the same, so those paths join this entry instead of a
/// second kind.
fn dependency_baseline_incomplete(warnings: &[super::Warning]) -> Vec<PlanIncompleteness> {
    let mut files = std::collections::BTreeSet::new();
    for warning in warnings {
        if matches!(
            warning.r#type.as_str(),
            "lockfile-no-baseline"
                | "package-manifest-no-baseline"
                | "dotnet-dependency-no-baseline"
                | "swift-manifest-no-baseline"
                | "swift-resolved-no-baseline"
        ) {
            files.insert(warning.file.clone());
        }
    }
    if files.is_empty() {
        Vec::new()
    } else {
        vec![PlanIncompleteness {
            kind: PlanIncompletenessKind::DependencyBaselineMissing,
            files: files.into_iter().collect(),
        }]
    }
}

type ExecutionGroupKey = (
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    Vec<String>,
    Option<String>,
    Vec<String>,
);

fn grouped_execution_targets(
    selected: &[super::SelectedTest],
    prefixes: &[String],
) -> Vec<GroupedExecutionTarget> {
    let mut groups: BTreeMap<ExecutionGroupKey, GroupedExecutionTarget> = BTreeMap::new();
    for test in selected {
        for target in &test.targets {
            let name = if target.runner == "swift" {
                prefix_name(&test.test_file, prefixes)
            } else {
                None
            };
            // Python targets may end in --settings rather than a file selector.
            let file = target
                .cwd
                .as_ref()
                .filter(|_| target.runner != "python")
                .and_then(|_| target.runner_args.last())
                .unwrap_or(&test.test_file);
            let (runner_args, mut selector) = split_runner_file_arg(target, file);
            let execution_file = execution_file::path(&target.runner, selector.as_mut(), file);
            let key = (
                target.cwd.clone(),
                target.runner.clone(),
                target.config.clone(),
                target.project.clone(),
                target.base_command.clone(),
                name.clone(),
                runner_args.clone(),
            );
            let group = groups.entry(key).or_insert_with(|| GroupedExecutionTarget {
                cwd: target.cwd.clone(),
                runner: target.runner.clone(),
                config: target.config.clone(),
                project: target.project.clone(),
                name,
                base_command: target.base_command.clone(),
                runner_args,
                test_files: Vec::new(),
            });
            if !group
                .test_files
                .iter()
                .any(|existing| existing == execution_file)
            {
                group.test_files.push(execution_file.to_owned());
            }
        }
    }
    cargo_merge::merge_cargo_execution_targets(groups.into_values().collect())
}

fn prefix_name(file: &str, prefixes: &[String]) -> Option<String> {
    prefixes
        .iter()
        .map(|prefix| prefix.trim_end_matches('/'))
        .filter(|prefix| !prefix.is_empty())
        .filter(|prefix| file == *prefix || file.starts_with(&format!("{prefix}/")))
        .max_by_key(|prefix| prefix.len())
        .map(str::to_string)
}

pub(crate) fn split_runner_file_arg(
    target: &TestExecutionTarget,
    test_file: &str,
) -> (Vec<String>, Option<String>) {
    no_mistakes_impacted_checks::split_runner_file_arg(
        &target.runner,
        &target.runner_args,
        test_file,
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "plan_finish/tests.rs"]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "plan_finish/dotnet_incomplete_tests.rs"]
mod dotnet_incomplete_tests;
