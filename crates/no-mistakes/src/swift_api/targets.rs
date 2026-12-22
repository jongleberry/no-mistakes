use crate::codebase::swift::xcode::{evaluate_file_against_binding, XcodeFileTestPlanMatch};
use crate::codebase::swift::SwiftFactMap;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct XcodeCommandMeta {
    pub workspace: bool,
    pub scheme: Option<String>,
    pub test_plan: Option<String>,
}

pub(super) struct TargetInfo {
    pub target: String,
    pub is_test: bool,
    pub package_root: PathBuf,
    pub xcode: Option<XcodeCommandMeta>,
}

pub(super) fn build_target_index(
    facts: &SwiftFactMap,
) -> anyhow::Result<HashMap<PathBuf, Vec<TargetInfo>>> {
    let mut targets: HashMap<PathBuf, Vec<TargetInfo>> = HashMap::new();
    for package in &facts.packages {
        crate::invocation::check_timeout()?;
        if let Some(origin) = &package.xcode {
            for binding in &origin.bindings {
                let xcode_meta = Some(XcodeCommandMeta {
                    workspace: binding.is_workspace,
                    scheme: binding.scheme.clone(),
                    test_plan: binding.test_plan.clone(),
                });
                for (name, target) in &package.targets {
                    if target.is_test && binding.is_test_target_disabled(name) {
                        continue;
                    }
                    for file in &target.members {
                        if target.is_test
                            && evaluate_file_against_binding(binding, name, facts.files.get(file))
                                == XcodeFileTestPlanMatch::AllExcluded
                        {
                            continue;
                        }
                        targets.entry(file.clone()).or_default().push(TargetInfo {
                            target: name.clone(),
                            is_test: target.is_test,
                            package_root: binding.container_path.clone(),
                            xcode: xcode_meta.clone(),
                        });
                    }
                }
            }
            continue;
        }
        for (name, target) in &package.targets {
            // Target names are unique only within a package, and nested packages
            // can share a name, so scope membership to this target's own source
            // roots rather than the (prefix-matching) package root.
            let files = facts.files_by_target.get(name).into_iter().flatten();
            for file in files.filter(|path| target.roots.iter().any(|r| path.starts_with(r))) {
                targets.entry(file.clone()).or_default().push(TargetInfo {
                    target: name.clone(),
                    is_test: target.is_test,
                    package_root: package.package_root.clone(),
                    xcode: None,
                });
            }
        }
    }
    Ok(targets)
}

pub(super) fn record_test_targets(
    root: &Path,
    targets: &HashMap<PathBuf, Vec<TargetInfo>>,
    path: &Path,
    seen: &mut BTreeSet<(String, String, Option<XcodeCommandMeta>)>,
) {
    let Some(infos) = targets.get(path) else {
        return;
    };
    for info in infos.iter().filter(|info| info.is_test) {
        let package = crate::codebase::ts_source::relative_slash_path(root, &info.package_root);
        seen.insert((info.target.clone(), package, info.xcode.clone()));
    }
}
