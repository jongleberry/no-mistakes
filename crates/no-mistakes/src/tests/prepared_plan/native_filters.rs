use super::PreparedTestPlanRequest;
use crate::tests::{SelectedTest, TestPlan};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

impl PreparedTestPlanRequest {
    // Group on the original target first. Filtering before grouping would run
    // the same class twice when both its declaration and extension changed.
    pub(crate) fn apply_native_filters(&self, plan: &mut TestPlan) {
        let mut mapped = HashMap::new();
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
                    mapped.insert(test.test_file.as_str(), classes);
                    for target in &mut test.targets {
                        narrow(
                            &mut target.runner_args,
                            target.project.as_deref(),
                            &target.runner,
                            classes,
                        );
                    }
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
            narrow(
                &mut group.runner_args,
                group.project.as_deref(),
                &group.runner,
                &union,
            );
        }
    }

    fn classes(&self, test: &SelectedTest) -> Result<&BTreeSet<String>, &'static str> {
        let path = crate::config::resolve(&self.root, Path::new(&test.test_file));
        let facts = match path.extension().and_then(|ext| ext.to_str()) {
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
        let names = classes
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("|");
        let module = project.unwrap_or_default();
        args.pop();
        args.push(format!(r"^{module}\.({names})/"));
    } else if runner == "dotnet" {
        let filter = classes
            .iter()
            .map(|name| format!("FullyQualifiedName~{name}"))
            .collect::<Vec<_>>()
            .join("|");
        args.extend(["--filter".into(), filter]);
    }
}
