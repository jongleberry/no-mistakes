use super::PreparedTestPlanRequest;
use no_mistakes_core::tests::{SelectedTest, TestPlan};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

impl PreparedTestPlanRequest {
    pub fn swift_facts(&self) -> Option<&no_mistakes_core::codebase::swift::SwiftFactMap> {
        self.prepared_test_projects.swift_facts()
    }

    // Group on the original target first. Filtering before grouping would run
    // the same class twice when both its declaration and extension changed.
    #[doc(hidden)]
    pub fn apply_native_filters(&self, plan: &mut TestPlan) {
        let mut mapped = HashMap::new();
        let mut oversized = BTreeSet::new();
        for test in &mut plan.selected_tests {
            if !test
                .targets
                .iter()
                .any(|t| matches!(t.runner.as_str(), "swift" | "dotnet"))
            {
                continue;
            }
            match self.classes(test) {
                Ok(classes) => {
                    test.native_scope.full_suite = Some(false);
                    mapped.insert(test.test_file.clone(), classes);
                }
                Err(reason) => {
                    test.native_scope.full_suite = Some(true);
                    test.native_scope.full_suite_reason = Some(reason.into());
                }
            }
        }
        'groups: for group in &mut plan.execution_targets {
            if !matches!(group.runner.as_str(), "swift" | "dotnet") {
                continue;
            }
            // One unknown member requires the original command for everyone.
            let mut union = BTreeSet::new();
            for file in &group.test_files {
                let Some(classes) = mapped.get(file.as_str()) else {
                    continue 'groups;
                };
                union.extend(classes.iter().cloned());
            }
            if group.runner == "dotnet" && oversized_filter(&union) {
                oversized.insert((
                    group.runner.clone(),
                    group.config.clone(),
                    group.project.clone(),
                    group.base_command.clone(),
                    group.runner_args.clone(),
                ));
                continue;
            }
            if super::xcode_filters::narrow_group(self, group, &mapped) {
                continue;
            }
            narrow(
                &mut group.runner_args,
                group.project.as_deref(),
                &group.runner,
                &union,
            );
        }
        for test in &mut plan.selected_tests {
            let Some(classes) = mapped.get(test.test_file.as_str()) else {
                continue;
            };
            let mut wide = false;
            for target in &mut test.targets {
                let (runner_args, _) = no_mistakes_core::tests::plan_finish::split_runner_file_arg(
                    target,
                    &test.test_file,
                );
                let key = (
                    target.runner.clone(),
                    target.config.clone(),
                    target.project.clone(),
                    target.base_command.clone(),
                    runner_args,
                );
                if target.runner == "dotnet" && oversized.contains(&key) {
                    wide = true;
                    continue;
                }
                if super::xcode_filters::narrow_target(self, target, &test.test_file, &mapped) {
                    continue;
                }
                narrow(
                    &mut target.runner_args,
                    target.project.as_deref(),
                    &target.runner,
                    classes,
                );
            }
            if wide {
                test.native_scope.full_suite = Some(true);
                test.native_scope.full_suite_reason =
                    Some("VSTest filter exceeds the command budget".into());
            }
        }
    }

    fn classes(&self, test: &SelectedTest) -> Result<&BTreeSet<String>, &'static str> {
        let path = no_mistakes_core::config::resolve(&self.root, Path::new(&test.test_file));
        let facts = match path.extension().and_then(|ext| ext.to_str()) {
            Some("feature") => return Err(no_mistakes_core::codebase::dotnet::SCENARIO_BLOCKER),
            Some("swift") => self
                .prepared_test_projects
                .swift_facts()
                .and_then(|facts| facts.files.get(&path))
                .map(|file| (&file.test_classes, file.filter_blocker, file.is_support)),
            Some("cs") => self
                .dotnet_facts()
                .and_then(|facts| facts.files.get(&path))
                .map(|file| (&file.test_classes, file.filter_blocker, file.is_support)),
            _ => None,
        };
        let (classes, blocker, support) = facts.ok_or("No prepared declarations for this file")?;
        if let Some(reason) = blocker {
            return Err(reason);
        }
        if support || classes.is_empty() {
            return Err("No test class resolved in this file");
        }
        if test.test_file.ends_with(".cs") && oversized_filter(classes) {
            return Err("VSTest filter exceeds the command budget");
        }
        for target in &test.targets {
            if target.runner == "swift"
                && !target.project.as_deref().is_some_and(|name| {
                    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
                })
            {
                return Err("Cannot resolve the Swift module name");
            }
        }
        Ok(classes)
    }
}

fn narrow(args: &mut Vec<String>, project: Option<&str>, runner: &str, classes: &BTreeSet<String>) {
    if runner == "swift" {
        let module = project.unwrap_or_default();
        if args
            .last()
            .is_some_and(|arg| arg.starts_with("-only-testing:"))
        {
            if classes.iter().any(|name| name.ends_with('(')) {
                return;
            }
            args.pop();
            for class in classes {
                args.push(format!("-only-testing:{module}/{class}"));
            }
            return;
        }
        let types_only = !classes.iter().any(|name| name.ends_with('('));
        let names = classes
            .iter()
            .map(|name| match name.strip_suffix('(') {
                Some(function) => format!(r"{function}\("),
                None if types_only => name.clone(),
                None => format!("{name}/"),
            })
            .collect::<Vec<_>>()
            .join("|");
        args.pop();
        let suffix = if types_only { "/" } else { "" };
        args.push(format!(r"^{module}\.({names}){suffix}"));
    } else if runner == "dotnet" {
        let filter = classes
            .iter()
            .map(|name| format!("FullyQualifiedName~{name}"))
            .collect::<Vec<_>>()
            .join("|");
        args.extend(["--filter".into(), filter]);
    }
}

// Leave room for the project path, runner and quoting on Windows. UTF-8
// byte length bounds the UTF-16 code units used by the process launcher.
fn oversized_filter(classes: &BTreeSet<String>) -> bool {
    classes
        .iter()
        .map(|name| "FullyQualifiedName~|".len() + name.len())
        .sum::<usize>()
        > 16_384
}
