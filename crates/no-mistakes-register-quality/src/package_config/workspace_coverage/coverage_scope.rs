// Split out of `scan` so that function stays under the CRAP complexity gate.
use super::patterns::{
    config_finding, covered_workspace_dirs, package_directories, unmatched_patterns,
    workspace_config_file,
};

use anyhow::Result;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::codebase::workspaces;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) struct WorkspaceCoverage {
    pub(super) findings: Vec<RuleFinding>,
    pub(super) workspace_globs: Vec<String>,
    pub(super) workspace_dirs: HashSet<String>,
}

pub(super) fn resolve_workspace(
    root: &Path,
    files: &[PathBuf],
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    package_roots: &[String],
) -> Result<WorkspaceCoverage> {
    let mut findings = Vec::new();
    // A packages conflict is reported when the workspace file is in scope.
    // Coverage still uses that file's own list, so an omitted directory is
    // not hidden behind the conflict.
    let owner = workspace_config_file(root, all_files);
    let owner_path = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_core::config::resolve(root, Path::new(&owner)),
    );
    let owner_in_scope = files.iter().any(|candidate| {
        no_mistakes_core::codebase::ts_resolver::normalize_path(candidate) == owner_path
    });
    let root_packages_on_conflict =
        record_packages_conflict(root, sources, &owner, owner_in_scope, &mut findings)?;
    let workspace_globs = match &root_packages_on_conflict {
        Some(globs) => globs.clone(),
        None => workspaces::load_workspace_globs_from_source_store(root, sources)?,
    };
    let workspace_dirs = resolved_workspace_dirs(
        root,
        all_files,
        sources,
        &workspace_globs,
        root_packages_on_conflict.is_some(),
    )?;
    // Workspace pattern existence uses the unfiltered inventory; packageRoots
    // existence checks the directory on disk under root so hidden or ignored
    // directories stay valid. The finding is still owned by the workspace file,
    // and a narrowed include must not report it when that file is outside the
    // rule scope.
    if owner_in_scope {
        push_unmatched(
            root,
            all_files,
            &owner,
            &workspace_globs,
            package_roots,
            &mut findings,
        )?;
    }
    Ok(WorkspaceCoverage {
        findings,
        workspace_globs,
        workspace_dirs,
    })
}

/// A `pnpm-workspace.yaml` that is empty or holds only comments.
pub(super) fn empty_pnpm_workspace(
    root: &Path,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> bool {
    let path = no_mistakes_core::config::resolve(root, Path::new("pnpm-workspace.yaml"));
    // A file that cannot be read is not empty: `resolve_workspace` reads it
    // next and reports the failure.
    no_mistakes_rule_kernel::source_access::reread_source(sources, &path).is_some_and(|source| {
        serde_yaml::from_str::<serde_yaml::Value>(&source).is_ok_and(|value| value.is_null())
    })
}

fn record_packages_conflict(
    root: &Path,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    owner: &str,
    owner_in_scope: bool,
    findings: &mut Vec<RuleFinding>,
) -> Result<Option<Vec<String>>> {
    if owner != "pnpm-workspace.yaml" {
        return Ok(None);
    }
    let Some(resolved) = workspaces::resolve_pnpm_include_at_root(root, sources)? else {
        return Ok(None);
    };
    if resolved.packages_invalid {
        anyhow::bail!("pnpm-workspace.yaml packages field must be a list of strings");
    }
    if owner_in_scope {
        for issue in resolved
            .load_errors
            .iter()
            .filter(|issue| issue.affects("packages"))
        {
            findings.push(config_finding(owner, "packages", &issue.message));
        }
    }
    if resolved
        .duplicates
        .iter()
        .any(|setting| setting == "packages")
    {
        if owner_in_scope {
            findings.push(config_finding(
                owner,
                "packages",
                "setting \"packages\" is claimed by more than one pnpm source",
            ));
        }
        return Ok(Some(resolved.root_packages));
    }
    Ok(None)
}

fn resolved_workspace_dirs(
    root: &Path,
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    workspace_globs: &[String],
    conflict: bool,
) -> Result<HashSet<String>> {
    if conflict {
        return covered_workspace_dirs(root, all_files, workspace_globs);
    }
    Ok(workspaces::load_from_source_store(root, sources)?
        .packages
        .iter()
        .map(|pkg| relative_slash_path(root, &pkg.dir))
        .collect())
}

fn push_unmatched(
    root: &Path,
    all_files: &[PathBuf],
    owner: &str,
    workspace_globs: &[String],
    package_roots: &[String],
    findings: &mut Vec<RuleFinding>,
) -> Result<()> {
    let package_dirs = package_directories(root, all_files);
    for pattern in unmatched_patterns(workspace_globs, &package_dirs)? {
        findings.push(config_finding(
            owner,
            &pattern,
            &format!("workspace pattern \"{pattern}\" does not correspond to a package directory"),
        ));
    }
    for package_root in missing_package_roots(root, package_roots) {
        findings.push(config_finding(
            owner,
            &package_root,
            &format!("configured packageRoot \"{package_root}\" directory does not exist"),
        ));
    }
    Ok(())
}

fn missing_package_roots(root: &Path, package_roots: &[String]) -> Vec<String> {
    let mut missing = Vec::new();
    for configured in package_roots {
        if !package_root_dir_exists(root, configured) && !missing.contains(configured) {
            missing.push(configured.clone());
        }
    }
    missing.sort();
    missing
}

fn package_root_dir_exists(root: &Path, configured: &str) -> bool {
    no_mistakes_invocation::RepoPath::parse(configured)
        .ok()
        .filter(|rel| !rel.is_root())
        .is_some_and(|rel| rel.to_os_path(root).is_dir())
}
