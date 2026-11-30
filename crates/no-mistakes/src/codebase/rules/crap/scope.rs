use anyhow::{Context, Result};
use git2::{Delta, DiffOptions, Repository};
use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rules_quality::crap::CrapScope;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) enum Selection {
    Project,
    Files(BTreeSet<PathBuf>),
    Diff(BTreeMap<String, ChangedLines>),
}

#[derive(Default)]
pub(super) struct ChangedLines {
    added: BTreeSet<u32>,
    deletion_anchors: BTreeSet<u32>,
}

impl Selection {
    pub(super) fn prepare(root: &Path, scope: &CrapScope, paths: &[PathBuf]) -> Result<Self> {
        Ok(match scope {
            CrapScope::Project => Self::Project,
            CrapScope::File { paths } => Self::Files(paths.iter().map(PathBuf::from).collect()),
            CrapScope::Diff { base } => Self::Diff(changed_lines(root, base, paths)?),
        })
    }

    pub(super) fn includes_file(&self, path: &str) -> bool {
        match self {
            Self::Project => true,
            Self::Files(paths) => paths.contains(Path::new(path)),
            Self::Diff(lines) => lines.contains_key(path),
        }
    }

    pub(super) fn unmatched_files(&self, root: &Path, files: &[PathBuf]) -> Vec<PathBuf> {
        let Self::Files(requested) = self else {
            return Vec::new();
        };
        let matched = files
            .iter()
            .map(|path| PathBuf::from(crate::codebase::ts_source::relative_slash_path(root, path)))
            .collect::<BTreeSet<_>>();
        requested.difference(&matched).cloned().collect()
    }

    pub(super) fn includes(&self, function: &FunctionComplexity) -> bool {
        self.includes_span(&function.file, function.start_line, function.end_line)
    }

    pub(super) fn includes_diagnostic(
        &self,
        root: &Path,
        sources: &crate::codebase::ts_source::SourceStore,
        finding: &no_mistakes_rule_kernel::finding::RuleFinding,
    ) -> bool {
        if !matches!(self, Self::Diff(_)) {
            return true;
        }
        let path = root.join(&finding.file);
        if path.extension().and_then(std::ffi::OsStr::to_str) != Some("rs") {
            return true;
        }
        let Ok(source) = sources.read_path(&path) else {
            return true;
        };
        let Ok(report) = sources.rust_complexity(&path, &source, &finding.file) else {
            return true;
        };
        let mut owners = report
            .opaque_macro_owners
            .into_iter()
            .filter(|(line, _)| *line == finding.line)
            .peekable();
        owners.peek().is_none()
            || owners.any(|(_, owner)| {
                owner.is_none_or(|(start, end)| self.includes_span(&finding.file, start, end))
            })
    }

    fn includes_span(&self, file: &str, start: u32, end: u32) -> bool {
        match self {
            Self::Diff(lines) => lines.get(file).is_some_and(|lines| {
                lines.added.range(start..=end).next().is_some()
                    || lines.deletion_anchors.range(start..end).next().is_some()
            }),
            _ => true,
        }
    }
}

fn changed_lines(
    root: &Path,
    base: &str,
    paths: &[PathBuf],
) -> Result<BTreeMap<String, ChangedLines>> {
    if paths.is_empty() {
        return Ok(BTreeMap::new());
    }
    let repo = Repository::discover(root).context("open repository for CRAP diff scope")?;
    let workdir = repo
        .workdir()
        .context("CRAP diff scope requires a Git worktree")?;
    let canonical_workdir = workdir.canonicalize()?;
    let canonical_root = root.canonicalize()?;
    let prefix = canonical_root
        .strip_prefix(&canonical_workdir)
        .context("CRAP diff root is outside the Git worktree")?;
    let base = repo
        .revparse_single(base)
        .context("resolve CRAP diff base")?
        .peel_to_commit()?;
    let head = repo.head()?.peel_to_commit()?;
    let merge_base = repo
        .find_commit(repo.merge_base(base.id(), head.id())?)?
        .tree()?;
    let mut options = DiffOptions::new();
    options
        .disable_pathspec_match(true)
        .context_lines(0)
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .show_untracked_content(true);
    for path in paths {
        let relative = path
            .strip_prefix(root)
            .context("CRAP diff target is outside its root")?;
        options.pathspec(prefix.join(relative));
    }
    let diff = repo.diff_tree_to_workdir_with_index(Some(&merge_base), Some(&mut options))?;
    let mut changed: BTreeMap<String, ChangedLines> = BTreeMap::new();
    diff.foreach(
        &mut |_, _| true,
        None,
        None,
        Some(&mut |delta, hunk, line| {
            let position = match (line.origin(), hunk) {
                ('+', _) => line.new_lineno().map(|number| (number, false)),
                ('-', Some(hunk)) if delta.status() != Delta::Deleted && hunk.new_lines() == 0 => {
                    // A deletion-only hunk is anchored at its preceding surviving line.
                    Some((hunk.new_start(), true))
                }
                _ => None,
            };
            let path = delta
                .new_file()
                .path()
                .and_then(|path| path.strip_prefix(prefix).ok());
            if let (Some(path), Some((number, deletion))) = (path, position) {
                let file = path
                    .to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/");
                let lines = changed.entry(file).or_default();
                if deletion {
                    lines.deletion_anchors.insert(number);
                } else {
                    lines.added.insert(number);
                }
            }
            true
        }),
    )?;
    Ok(changed)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
