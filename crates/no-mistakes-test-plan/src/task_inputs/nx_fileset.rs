//! One Nx fileset: its token, its scope, and what to do when it cannot be read.

use super::compile::compile_file_set;
use super::patterns::{is_literal, split_entry, FileSet, TaskGlob, Tool};
use super::unanalyzable_warning;
use no_mistakes_core::tests::Warning;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NxScope {
    Project,
    Workspace,
}

/// A fileset in its scope. `None` is an exclusion that was ignored: it still counts toward
/// its group, so a group of exclusions alone keeps selecting the rest of its scope.
pub(super) type NxEntry = (NxScope, Option<TaskGlob>);

pub(super) struct NxProject<'a> {
    pub(super) name: Option<&'a str>,
    pub(super) root: &'a str,
}

/// Nx hashes `{projectRoot}` and `{workspaceRoot}` filesets apart, so an exclusion in one
/// cannot remove a file the other selects.
pub(super) fn compile_scopes(
    entries: Vec<NxEntry>,
    project_root: &str,
    file: &str,
    warnings: &mut Vec<Warning>,
) -> Vec<FileSet> {
    let (project, workspace): (Vec<_>, Vec<_>) = entries
        .into_iter()
        .partition(|(scope, _)| *scope == NxScope::Project);
    [(project, project_root), (workspace, "")]
        .into_iter()
        .filter(|(group, _)| !group.is_empty())
        .map(|(group, base)| {
            // A group of exclusions alone selects every other file in its scope.
            let only_exclusions = group
                .iter()
                .all(|(_, glob)| glob.as_ref().is_none_or(|glob| glob.negated));
            let mut globs: Vec<TaskGlob> = group.into_iter().filter_map(|(_, glob)| glob).collect();
            if only_exclusions {
                globs.push(TaskGlob::new(Tool::Nx, false, base, "**"));
            }
            compile_file_set(Tool::Nx, &globs, None, file, warnings)
        })
        .collect()
}

/// `None` is a blank entry, which was skipped.
pub(super) fn expand_nx_fileset(
    raw: &str,
    project: &NxProject<'_>,
    file: &str,
    warnings: &mut Vec<Warning>,
) -> Option<NxEntry> {
    let Some((negated, body)) = split_entry(raw, file, warnings) else {
        return ignored_exclusion(raw);
    };
    let (scope, base, rest) = if let Some(rest) = token_rest(body, "{workspaceRoot}") {
        (NxScope::Workspace, "", rest)
    } else if let Some(rest) = token_rest(body, "{projectRoot}") {
        (NxScope::Project, project.root, rest)
    } else {
        // Nx rejects this, and an undefined named input, so nothing says what it names.
        let why = "is not a named input and does not start with `{projectRoot}/` or \
                   `{workspaceRoot}/`";
        return Some(if negated {
            warnings.push(skipped(file, raw, why, "ignoring the exclusion"));
            (NxScope::Project, None)
        } else {
            warnings.push(skipped(file, raw, why, "selecting every file"));
            (NxScope::Workspace, Some(TaskGlob::everything()))
        });
    };
    // Nx matches `.` and `..` as text; resolving them could exclude more than it does.
    if rest
        .split('/')
        .any(|segment| segment == "." || segment == "..")
    {
        let why = "has a `.` or `..` segment";
        if negated {
            warnings.push(skipped(file, raw, why, "ignoring the exclusion"));
            return Some((scope, None));
        }
        warnings.push(skipped(file, raw, why, "resolving it"));
    }
    if project.name.is_none() && rest.contains("{projectName}") {
        let why = "names `{projectName}` in a project without a `name`";
        if negated {
            warnings.push(skipped(file, raw, why, "ignoring the exclusion"));
            return Some((scope, None));
        }
        warnings.push(skipped(file, raw, why, "matching any name"));
    }
    let literal = is_literal(
        Tool::Nx,
        &rest
            .replace("{projectRoot}", "")
            .replace("{projectName}", ""),
    );
    let name = project
        .name
        .map_or_else(|| "*".to_string(), globset::escape);
    let pattern = rest
        .replace("{projectRoot}", &globset::escape(project.root))
        .replace("{projectName}", &name);
    let glob = TaskGlob {
        literal,
        ..TaskGlob::new(Tool::Nx, negated, base, &pattern)
    };
    Some((scope, Some(glob)))
}

/// An exclusion `split_entry` ignored still leaves the rest of its scope selected.
fn ignored_exclusion(raw: &str) -> Option<NxEntry> {
    let body = raw.trim().strip_prefix('!')?.trim_start();
    // A lone `!` is blank, not an exclusion.
    if body.is_empty() {
        return None;
    }
    let scope = match token_rest(body, "{workspaceRoot}") {
        Some(_) => NxScope::Workspace,
        None => NxScope::Project,
    };
    Some((scope, None))
}

fn skipped(file: &str, raw: &str, why: &str, consequence: &str) -> Warning {
    unanalyzable_warning(
        file,
        format!("Nx input `{raw}` in `{file}` {why}; {consequence}"),
    )
}

/// The pattern under a leading `token`; a bare token means everything under it.
fn token_rest<'a>(body: &'a str, token: &str) -> Option<&'a str> {
    match body.strip_prefix(token)? {
        "" => Some("**"),
        rest => rest.strip_prefix('/'),
    }
}
