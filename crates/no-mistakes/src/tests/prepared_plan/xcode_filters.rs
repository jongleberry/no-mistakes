use super::PreparedTestPlanRequest;
use no_mistakes::codebase::swift::xcode::{
    evaluate_file_against_binding, XcodeFileTestPlanMatch, XcodeTestSelector,
};
use no_mistakes::codebase::ts_source::relative_slash_path;
use no_mistakes::config::v2::schema::SwiftConfig;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

pub(super) fn narrow_group(
    req: &PreparedTestPlanRequest,
    group: &mut crate::tests::GroupedExecutionTarget,
    mapped: &HashMap<String, &BTreeSet<String>>,
) -> bool {
    group.runner == "swift"
        && narrow_xcode_only_testing(
            req,
            group.config.as_deref(),
            group.project.as_deref(),
            &mut group.runner_args,
            &group.test_files,
            mapped,
        )
}

pub(super) fn narrow_target(
    req: &PreparedTestPlanRequest,
    target: &mut no_mistakes::codebase::test_discovery::TestExecutionTarget,
    test_file: &String,
    mapped: &HashMap<String, &BTreeSet<String>>,
) -> bool {
    target.runner == "swift"
        && narrow_xcode_only_testing(
            req,
            target.config.as_deref(),
            target.project.as_deref(),
            &mut target.runner_args,
            std::slice::from_ref(test_file),
            mapped,
        )
}

/// Narrows `-only-testing:<Target>` using the bound `.xctestplan`'s
/// `selectedTests` / `skippedTests` when active. Returns `true` if handled.
fn narrow_xcode_only_testing(
    req: &PreparedTestPlanRequest,
    config: Option<&str>,
    project: Option<&str>,
    runner_args: &mut Vec<String>,
    test_files: &[String],
    mapped: &HashMap<String, &BTreeSet<String>>,
) -> bool {
    let root = &req.root;
    let Some(facts) = req.swift_facts() else {
        return false;
    };
    let Some(container) = config else {
        return false;
    };
    let Some(module) = project else {
        return false;
    };
    if !runner_args
        .last()
        .is_some_and(|arg| arg.starts_with("-only-testing:"))
    {
        return false;
    }
    let normalized = SwiftConfig::normalize_package_key(container);
    let scheme = flag_value(runner_args, "-scheme");
    let test_plan = flag_value(runner_args, "-testPlan");
    let Some(binding) = facts.packages.iter().find_map(|pkg| {
        let origin = pkg.xcode.as_ref()?;
        if !pkg.targets.contains_key(module) {
            return None;
        }
        origin.bindings.iter().find(|b| {
            SwiftConfig::normalize_package_key(&relative_slash_path(root, &b.container_path))
                == normalized
                && b.scheme.as_deref() == scheme
                && b.test_plan.as_deref() == test_plan
        })
    }) else {
        return false;
    };
    let Some(filter) = binding.target_filters.get(module) else {
        return false;
    };
    if !filter.is_active() {
        return false;
    }

    let mut narrowed = BTreeSet::new();
    for file in test_files {
        let abs = crate::config::resolve(root, Path::new(file));
        match evaluate_file_against_binding(binding, module, facts.files.get(&abs)) {
            XcodeFileTestPlanMatch::AllExcluded => {}
            XcodeFileTestPlanMatch::NoRestriction => {
                let Some(classes) = mapped.get(file.as_str()) else {
                    return true;
                };
                if classes.iter().any(|name| name.ends_with('(')) {
                    return true;
                }
                for class in *classes {
                    narrowed.insert(format!("-only-testing:{module}/{class}"));
                }
            }
            XcodeFileTestPlanMatch::Narrowed(selectors) => {
                if selectors
                    .iter()
                    .any(|s| matches!(s, XcodeTestSelector::TopLevel))
                {
                    return true;
                }
                for selector in selectors {
                    match selector {
                        XcodeTestSelector::Class(class) => {
                            narrowed.insert(format!("-only-testing:{module}/{class}"));
                        }
                        XcodeTestSelector::Method { class, arg } => {
                            narrowed.insert(format!("-only-testing:{module}/{class}/{arg}"));
                        }
                        XcodeTestSelector::TopLevel => {}
                    }
                }
            }
        }
    }
    if !narrowed.is_empty() {
        runner_args.pop();
        runner_args.extend(narrowed);
    }
    true
}

fn flag_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.windows(2)
        .find_map(|pair| (pair[0] == flag).then_some(pair[1].as_str()))
}
