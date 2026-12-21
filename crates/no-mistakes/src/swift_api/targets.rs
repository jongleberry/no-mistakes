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
        let (owner_root, xcode_meta) = match &package.xcode {
            Some(origin) => (
                origin.container_path.clone(),
                Some(XcodeCommandMeta {
                    workspace: origin.is_workspace,
                    scheme: origin.scheme.clone(),
                    test_plan: origin.test_plan.clone(),
                }),
            ),
            None => (package.package_root.clone(), None),
        };
        for (name, target) in &package.targets {
            if let Some(origin) = &package.xcode {
                if origin.disabled_test_targets.contains(name)
                    || (origin.has_test_plan
                        && !origin.plan_enabled_test_targets.is_empty()
                        && !origin.plan_enabled_test_targets.contains(name))
                {
                    continue;
                }
                for file in &target.members {
                    targets.entry(file.clone()).or_default().push(TargetInfo {
                        target: name.clone(),
                        is_test: target.is_test,
                        package_root: owner_root.clone(),
                        xcode: xcode_meta.clone(),
                    });
                }
                continue;
            }
            // Target names are unique only within a package, and nested packages
            // can share a name, so scope membership to this target's own source
            // roots rather than the (prefix-matching) package root.
            let files = facts.files_by_target.get(name).into_iter().flatten();
            for file in files.filter(|path| target.roots.iter().any(|r| path.starts_with(r))) {
                targets.entry(file.clone()).or_default().push(TargetInfo {
                    target: name.clone(),
                    is_test: target.is_test,
                    package_root: owner_root.clone(),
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
