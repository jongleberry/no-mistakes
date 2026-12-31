use crate::prepared_plan::javascript_dependency_framework;
use no_mistakes_core::codebase::lockfile::{self, LockfileDiff, PackageManager, ResolvedPackage};
use no_mistakes_core::tests::lockfile_changes::native_framework;
use no_mistakes_core::tests::{TestFramework, Warning};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub fn applies(file: &str, framework: Option<TestFramework>) -> bool {
    framework.is_none_or(|runner| {
        native_framework(file).map_or_else(
            || javascript_dependency_framework(framework),
            |owner| owner == runner,
        )
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposerNamespace {
    pub kind: lockfile::validate::ComposerAutoloadKind,
    pub prefix: String,
}

#[derive(Clone, Default)]
pub struct LockfileAnalysis {
    pub namespaces: BTreeMap<PathBuf, BTreeMap<String, Vec<ComposerNamespace>>>,
    pub diff_by_lockfile: Vec<(PathBuf, LockfileDiff)>,
    pub pnpm_importer_paths: BTreeMap<PathBuf, BTreeMap<String, Vec<String>>>,
    pub pnpm_optional_packages: BTreeMap<PathBuf, Vec<String>>,
    pub warnings: Vec<Warning>,
    pub fallback_triggered: bool,
}

pub(super) fn record_lockfile_diff(
    file: &Path,
    manager: PackageManager,
    old_content: &str,
    new_content: &str,
    packages: (&[ResolvedPackage], &[ResolvedPackage]),
    analysis: &mut LockfileAnalysis,
) {
    let mut lf_diff = lockfile::diff(packages.0, packages.1);
    if manager == PackageManager::Pnpm {
        let changed_names: Vec<String> = lf_diff.all_changed_names().map(str::to_string).collect();
        let impact = lockfile::pnpm::plan_impact(old_content, new_content, changed_names);
        analysis
            .pnpm_importer_paths
            .insert(file.to_path_buf(), impact.importer_paths);
        if !impact.optional_names.is_empty() {
            analysis
                .pnpm_optional_packages
                .insert(file.to_path_buf(), impact.optional_names);
        }
        lf_diff.added.clear();
        lf_diff.removed.clear();
        lf_diff.changed = impact.names;
    }
    if !lf_diff.is_empty() {
        analysis
            .diff_by_lockfile
            .push((file.to_path_buf(), lf_diff));
    }
}

pub(super) fn push_no_baseline_warning(
    root: &Path,
    file: &Path,
    native: bool,
    trailing_dot: bool,
    warnings: &mut Vec<Warning>,
    fallback_triggered: &mut bool,
    message: impl FnOnce(&str) -> String,
) {
    let rel = no_mistakes_core::tests::plan::relative_path(root, file);
    let suffix = match (native, trailing_dot) {
        (true, _) => ". Run the affected suite or enable unaccountedChangedFilesFallback.",
        (false, true) => "; full-suite selection requires global fallback opt-in.",
        (false, false) => "; full-suite selection requires global fallback opt-in",
    };
    let message = format!("{}{suffix}", message(&rel));
    warnings.push(Warning {
        r#type: "lockfile-no-baseline".to_string(),
        message,
        file: rel,
        line: None,
    });
    *fallback_triggered |= !native;
}

pub(super) fn push_validation_warning(
    root: &Path,
    file: &Path,
    error: lockfile::validate::LockfileValidationError,
    native: bool,
    warnings: &mut Vec<Warning>,
) {
    let rel = no_mistakes_core::tests::plan::relative_path(root, file);
    let message = if native {
        format!(
            "`{rel}` has {} at a compared revision. Run the affected suite or enable unaccountedChangedFilesFallback.",
            error.description
        )
    } else {
        format!(
            "`{rel}` has {} at a compared revision; full-suite selection requires global fallback opt-in",
            error.description
        )
    };
    warnings.push(Warning {
        r#type: error.kind.to_string(),
        message,
        file: rel,
        line: None,
    });
}

/// `Ok(None)` reports that `dir` is not inside a Git repository (or the
/// probe otherwise failed for a non-timeout reason); a deadline timeout
/// propagates as `Err` instead, so a strict caller like
/// `git_diff::classify_git_diff_failure` can tell the two apart. Callers
/// that are infallible by design (`analyze_lockfile_changes`) collapse
/// both back into their own fallback via `.ok().flatten()`.
pub(crate) fn find_git_root(dir: &Path) -> std::io::Result<Option<PathBuf>> {
    let mut command = std::process::Command::new("git");
    command
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(dir);
    let output = match no_mistakes_invocation::command_output(&mut command) {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::TimedOut => return Err(error),
        Err(_) => return Ok(None),
    };
    if !output.status.success() {
        return Ok(None);
    }
    Ok(String::from_utf8(output.stdout)
        .ok()
        .map(|s| PathBuf::from(s.trim())))
}
