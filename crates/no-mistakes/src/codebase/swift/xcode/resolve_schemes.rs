use super::types::SwiftXcodeDiagnostic;
use crate::codebase::swift::SwiftPackageFacts;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::XcodeContainerConfig;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn resolve_scheme(
    container_path: &Path,
    extra_containers: &[PathBuf],
    container: &XcodeContainerConfig,
    all_files: &[PathBuf],
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> Option<String> {
    if let Some(scheme) = &container.scheme {
        return Some(scheme.trim().to_string());
    }
    let scheme_dirs: BTreeSet<PathBuf> = std::iter::once(container_path)
        .chain(extra_containers.iter().map(PathBuf::as_path))
        .map(|base| base.join("xcshareddata").join("xcschemes"))
        .collect();
    let mut found: Vec<String> = all_files
        .iter()
        .filter(|path| {
            path.parent()
                .is_some_and(|parent| scheme_dirs.contains(parent))
                && is_xcscheme(path)
        })
        .filter_map(|path| {
            path.file_stem()
                .and_then(|s| s.to_str())
                .map(str::to_string)
        })
        .collect();
    found.sort();
    found.dedup();
    if found.len() == 1 {
        return found.pop();
    }
    let has_user_schemes = has_xcuserdata_schemes(container_path, extra_containers, all_files);
    diagnostics.push(SwiftXcodeDiagnostic {
        path: container_path.to_path_buf(),
        message: if found.is_empty() && has_user_schemes {
            "No `scheme` configured and no shared `.xcscheme` found (only user-private `xcuserdata` schemes exist); set `scheme` under `tests.swift.xcode`"
                .to_string()
        } else if found.is_empty() {
            "No `scheme` configured and no shared `.xcscheme` found; set `scheme` under `tests.swift.xcode`"
                .to_string()
        } else {
            format!(
                "Multiple shared schemes found ({}); set `scheme` under `tests.swift.xcode`",
                found.join(", ")
            )
        },
    });
    None
}

fn is_xcscheme(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("xcscheme"))
}

fn has_xcuserdata_schemes(
    container_path: &Path,
    extra_containers: &[PathBuf],
    all_files: &[PathBuf],
) -> bool {
    let roots: Vec<PathBuf> = std::iter::once(container_path)
        .chain(extra_containers.iter().map(PathBuf::as_path))
        .map(|base| base.join("xcuserdata"))
        .collect();
    all_files.iter().any(|path| {
        is_xcscheme(path)
            && path
                .parent()
                .and_then(|p| p.file_name())
                .is_some_and(|n| n == "xcschemes")
            && roots.iter().any(|root| path.starts_with(root))
    })
}

pub(super) fn warn_unconfigured_scheme_test_plans(
    packages: &[SwiftPackageFacts],
    all_files: &[PathBuf],
    sources: Option<&SourceStore>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) {
    let mut parsed_checked = BTreeSet::new();
    let mut unconfigured_checked = BTreeSet::new();
    for pkg in packages {
        let Some(origin) = &pkg.xcode else { continue };
        for binding in &origin.bindings {
            let Some(scheme) = binding.scheme.as_deref() else {
                continue;
            };
            let needs_plan_warning = binding.raw_test_plan.is_none()
                && binding.test_plan.is_none()
                && !binding.excludes_unlisted_targets;
            let candidates = [
                binding
                    .container_path
                    .join("xcshareddata")
                    .join("xcschemes")
                    .join(format!("{scheme}.xcscheme")),
                origin
                    .project_path
                    .join("xcshareddata")
                    .join("xcschemes")
                    .join(format!("{scheme}.xcscheme")),
            ];
            for scheme_path in candidates {
                if !all_files.contains(&scheme_path) {
                    continue;
                }
                let first_parse = parsed_checked.insert(scheme_path.clone());
                let check_unconfigured =
                    needs_plan_warning && unconfigured_checked.insert(scheme_path.clone());
                if !first_parse && !check_unconfigured {
                    continue;
                }
                let src = match SourceStore::read_prepared_or_open(sources, &scheme_path) {
                    Ok(src) => src,
                    Err(error) => {
                        if first_parse {
                            diagnostics.push(SwiftXcodeDiagnostic {
                                path: scheme_path,
                                message: format!("Cannot read shared scheme `{scheme}`: {error}"),
                            });
                        }
                        continue;
                    }
                };
                let doc = match roxmltree::Document::parse(&src) {
                    Ok(doc) => doc,
                    Err(error) => {
                        if first_parse {
                            diagnostics.push(SwiftXcodeDiagnostic {
                                path: scheme_path,
                                message: format!("Malformed shared scheme `{scheme}` XML: {error}"),
                            });
                        }
                        continue;
                    }
                };
                if !check_unconfigured {
                    continue;
                }
                let refs: Vec<&str> = doc
                    .descendants()
                    .filter(|n| n.has_tag_name("TestPlanReference"))
                    .filter_map(|n| n.attribute("reference"))
                    .collect();
                if !refs.is_empty() {
                    diagnostics.push(SwiftXcodeDiagnostic {
                        path: scheme_path,
                        message: format!(
                            "Shared scheme `{scheme}` references `.xctestplan` file(s) ({}); configure `testPlan` or `testPlans` under `tests.swift.xcode`",
                            refs.join(", ")
                        ),
                    });
                }
            }
        }
    }
}
