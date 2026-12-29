use super::prepared_plan::revisions::RevisionSources;
use super::Warning;
use no_mistakes::codebase::lockfile;
use std::path::{Path, PathBuf};

mod helpers;
mod native;
pub(super) use helpers::find_git_root;
pub(crate) use helpers::LockfileAnalysis;
use helpers::{push_validation_warning, record_lockfile_diff};
pub(crate) use native::{applies, native_framework, native_manager};

pub(crate) fn analyze_lockfile_changes(
    root: &Path,
    all_files: &[PathBuf],
    revisions: &RevisionSources,
) -> LockfileAnalysis {
    let mut analysis = LockfileAnalysis::default();
    let mut warnings = Vec::new();
    let mut fallback_triggered = false;

    for file in all_files {
        let basename = file.file_name().and_then(|n| n.to_str()).unwrap_or("");

        if lockfile::is_binary_lockfile(basename) {
            let rel = crate::tests::plan::relative_path(root, file);
            warnings.push(Warning {
                r#type: "lockfile-binary-unsupported".to_string(),
                message: format!(
                    "`{}` is a binary lockfile and cannot be analyzed for package changes; full-suite selection requires global fallback opt-in",
                    rel
                ),
                file: rel,
                line: None,
            });
            fallback_triggered = true;
            continue;
        }

        let Some(manager) =
            lockfile::detect_planning_manager(basename).or_else(|| native_manager(basename))
        else {
            continue;
        };

        if revisions.base_name().is_none() && !revisions.is_diff_only() {
            let rel = crate::tests::plan::relative_path(root, file);
            warnings.push(Warning {
                r#type: "lockfile-no-baseline".to_string(),
                message: format!(
                    "Could not determine old content of `{rel}`. Provide `--base` to enable targeted lockfile analysis; full-suite selection requires global fallback opt-in."
                ),
                file: rel,
                line: None,
            });
            fallback_triggered = true;
            continue;
        }

        let new_content = if let Some(head) = revisions.head_name() {
            match revisions.read_after(file) {
                Some(content) => content,
                None => {
                    let rel = crate::tests::plan::relative_path(root, file);
                    if !revisions.head_ref_exists() {
                        warnings.push(Warning {
                            r#type: "lockfile-no-baseline".to_string(),
                            message: format!(
                                "Could not read `{}` at head ref `{}`; full-suite selection requires global fallback opt-in",
                                rel, head
                            ),
                            file: rel,
                            line: None,
                        });
                        fallback_triggered = true;
                        continue;
                    }
                    // Valid head ref but file deleted at head — treat new content as empty
                    std::sync::Arc::from("")
                }
            }
        } else if revisions.is_diff_only() {
            let rel = crate::tests::plan::relative_path(root, file);
            warnings.push(Warning {
                r#type: "lockfile-no-baseline".to_string(),
                message: format!(
                    "Could not determine new content of `{}` in diff-only mode. Provide `--head` to enable targeted lockfile analysis; full-suite selection requires global fallback opt-in.",
                    rel
                ),
                file: rel,
                line: None,
            });
            fallback_triggered = true;
            continue;
        } else {
            revisions.read_after_or_empty(file)
        };
        let mut parse = |content: &str| {
            lockfile::validate::planning_packages(manager, content, |package, namespace| {
                analysis
                    .namespaces
                    .entry(file.to_owned())
                    .or_default()
                    .entry(package.to_owned())
                    .or_default()
                    .push(namespace.replace('\\', ".").to_ascii_lowercase());
            })
            .map_err(|error| {
                push_validation_warning(root, file, error, &mut warnings);
                fallback_triggered = true;
            })
        };
        let Ok(new_packages) = parse(&new_content) else {
            continue;
        };

        match revisions.base_name() {
            Some(base) => match revisions.read_base(file) {
                Some(old) => {
                    let Ok(old_packages) = parse(&old) else {
                        continue;
                    };
                    if manager == lockfile::PackageManager::Pnpm {
                        let sections = lockfile::pnpm::changed_unmodeled_installation_sections(
                            &old,
                            &new_content,
                        );
                        if !sections.is_empty() {
                            let rel = crate::tests::plan::relative_path(root, file);
                            warnings.push(Warning {
                                r#type: "lockfile-pnpm-unmodeled-installation-section".to_string(),
                                message: format!(
                                    "`{rel}` changed pnpm installation section(s) {}; full-suite selection requires global fallback opt-in",
                                    sections.join(", ")
                                ),
                                file: rel,
                                line: None,
                            });
                            fallback_triggered = true;
                            continue;
                        }
                    }
                    record_lockfile_diff(
                        file,
                        manager,
                        &old,
                        &new_content,
                        (&old_packages, &new_packages),
                        &mut analysis,
                    );
                }
                None => {
                    if !revisions.base_ref_exists() {
                        let rel = crate::tests::plan::relative_path(root, file);
                        warnings.push(Warning {
                            r#type: "lockfile-no-baseline".to_string(),
                            message: format!(
                                "Could not read `{}` at base ref `{}`; full-suite selection requires global fallback opt-in",
                                rel, base
                            ),
                            file: rel,
                            line: None,
                        });
                        fallback_triggered = true;
                    } else {
                        record_lockfile_diff(
                            file,
                            manager,
                            "",
                            &new_content,
                            (&[], &new_packages),
                            &mut analysis,
                        );
                    }
                }
            },
            None => {
                let rel = crate::tests::plan::relative_path(root, file);
                warnings.push(Warning {
                    r#type: "lockfile-no-baseline".to_string(),
                    message: format!(
                        "Could not determine old content of `{}`. Provide `--base` to enable targeted lockfile analysis; full-suite selection requires global fallback opt-in.",
                        rel
                    ),
                    file: rel,
                    line: None,
                });
                fallback_triggered = true;
            }
        }
    }

    analysis.warnings = warnings;
    analysis.fallback_triggered = fallback_triggered;
    analysis
}
