use super::prepared_plan::revisions::RevisionSources;
use no_mistakes_core::codebase::lockfile;
use no_mistakes_core::tests::Warning;
use std::path::{Path, PathBuf};

mod helpers;
mod native;
pub(super) use helpers::find_git_root;
#[doc(hidden)]
pub use helpers::LockfileAnalysis;
use helpers::{
    push_no_baseline_warning, push_validation_warning, record_lockfile_diff, ComposerNamespace,
};
pub use native::applies;
#[doc(hidden)]
pub use native::{native_framework, native_manager};

#[doc(hidden)]
pub fn analyze_lockfile_changes(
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
            let rel = no_mistakes_core::tests::plan::relative_path(root, file);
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

        let native = native_manager(basename);
        let Some(manager) = lockfile::detect_planning_manager(basename).or(native) else {
            continue;
        };
        let is_native = native.is_some();

        if revisions.base_name().is_none() && !revisions.is_diff_only() {
            push_no_baseline_warning(
                root,
                file,
                is_native,
                true,
                &mut warnings,
                &mut fallback_triggered,
                |rel| {
                    format!("Could not determine old content of `{rel}`. Provide `--base` to enable targeted lockfile analysis")
                },
            );
            continue;
        }

        let new_content = if let Some(head) = revisions.head_name() {
            match revisions.read_after(file) {
                Some(content) => content,
                None => {
                    if !revisions.head_ref_exists() {
                        push_no_baseline_warning(
                            root,
                            file,
                            is_native,
                            false,
                            &mut warnings,
                            &mut fallback_triggered,
                            |rel| format!("Could not read `{rel}` at head ref `{head}`"),
                        );
                        continue;
                    }
                    // Valid head ref but file deleted at head — treat new content as empty
                    std::sync::Arc::from("")
                }
            }
        } else if revisions.is_diff_only() {
            push_no_baseline_warning(
                root,
                file,
                is_native,
                true,
                &mut warnings,
                &mut fallback_triggered,
                |rel| {
                    format!("Could not determine new content of `{rel}` in diff-only mode. Provide `--head` to enable targeted lockfile analysis")
                },
            );
            continue;
        } else {
            revisions.read_after_or_empty(file)
        };
        let mut parse = |content: &str| {
            lockfile::validate::planning_packages(manager, content, |package, kind, namespace| {
                analysis
                    .namespaces
                    .entry(file.to_owned())
                    .or_default()
                    .entry(package.to_owned())
                    .or_default()
                    .push(ComposerNamespace {
                        kind,
                        prefix: namespace.replace('\\', ".").to_ascii_lowercase(),
                    });
            })
            .map_err(|error| {
                push_validation_warning(root, file, error, is_native, &mut warnings);
                fallback_triggered |= !is_native;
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
                            let rel = no_mistakes_core::tests::plan::relative_path(root, file);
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
                        push_no_baseline_warning(
                            root,
                            file,
                            is_native,
                            false,
                            &mut warnings,
                            &mut fallback_triggered,
                            |rel| format!("Could not read `{rel}` at base ref `{base}`"),
                        );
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
                push_no_baseline_warning(
                    root,
                    file,
                    is_native,
                    true,
                    &mut warnings,
                    &mut fallback_triggered,
                    |rel| {
                        format!("Could not determine old content of `{rel}`. Provide `--base` to enable targeted lockfile analysis")
                    },
                );
            }
        }
    }

    analysis.warnings = warnings;
    analysis.fallback_triggered = fallback_triggered;
    analysis
}
