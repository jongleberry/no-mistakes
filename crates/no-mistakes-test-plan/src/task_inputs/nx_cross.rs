//! The inputs Nx hashes from other projects: `^name`, `{ "input", "projects" }` and
//! `"dependencies": true`. Whatever cannot be resolved selects every file, and warns.

use super::nx_expand::is_legacy_word;
use super::nx_graph::{dependencies, Gaps};
use super::nx_in_project::in_project;
use super::nx_project_patterns::{matching, Matched};
use super::nx_referencing::{analyzes_sources, referencing_node, Referencing};
use super::patterns::FileSet;
use super::{unanalyzable_warning, TaskInputView};
use no_mistakes_core::tests::Warning;
use std::collections::{BTreeMap, BTreeSet};

/// An input read in each project it is applied to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum DepInput {
    Named(String),
    Fileset(String),
}

#[derive(Debug)]
pub(super) enum CrossInput {
    /// Applied to every dependency of the referencing project.
    Dependencies(DepInput),
    /// Applied to the projects the patterns pick, or to their dependencies.
    Projects {
        patterns: Vec<String>,
        input: String,
        dependencies: bool,
    },
    /// Already warned about.
    Unresolved,
}

pub(super) fn compile_cross(
    view: &TaskInputView<'_>,
    from: &Referencing<'_>,
    cross: &[CrossInput],
    own: &[FileSet],
    warnings: &mut Vec<Warning>,
) -> Vec<FileSet> {
    if cross.is_empty() {
        return Vec::new();
    }
    let projects = view.nx_projects();
    let nodes = &projects.nodes;
    let start = referencing_node(view, projects, from);
    // Each project's walk, made once however many entries start there.
    let mut start_found: Option<BTreeSet<usize>> = None;
    let mut found_from: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let mut wanted = BTreeSet::new();
    let mut gaps = Gaps::default();
    let mut walked = false;
    let mut everything = false;
    for entry in cross {
        match entry {
            CrossInput::Unresolved => everything = true,
            CrossInput::Dependencies(input) => {
                walked = true;
                let Some(start) = &start else {
                    gaps.problems.insert(
                        "which project this target belongs to is unknown; set `project` in the \
                         task input"
                            .to_string(),
                    );
                    continue;
                };
                let found =
                    start_found.get_or_insert_with(|| dependencies(projects, start, &mut gaps));
                wanted.extend(found.iter().map(|&index| (index, input.clone())));
            }
            CrossInput::Projects {
                patterns,
                input,
                dependencies: of_dependencies,
            } => {
                let patterns: Vec<&str> = patterns.iter().map(String::as_str).collect();
                let matched = matching(nodes, &patterns, false);
                report_patterns(from, input, &matched, &mut gaps, warnings);
                let input = DepInput::Named(input.clone());
                for index in matched.projects {
                    if *of_dependencies {
                        walked = true;
                        let found = found_from
                            .entry(index)
                            .or_insert_with(|| dependencies(projects, &nodes[index], &mut gaps));
                        wanted.extend(found.iter().map(|&found| (found, input.clone())));
                    } else {
                        wanted.insert((index, input.clone()));
                    }
                }
            }
        }
    }

    let mut sets = Vec::new();
    for (index, input) in wanted {
        let node = &nodes[index];
        match in_project(node, &input, from, warnings) {
            Ok(project_sets) => sets.extend(project_sets),
            Err(problem) => {
                gaps.problems.insert(problem);
            }
        }
    }
    for kept in &gaps.kept {
        warnings.push(unanalyzable_warning(from.file, kept.as_str()));
    }
    for problem in &gaps.problems {
        warnings.push(unanalyzable_warning(
            from.file,
            format!("{problem}; selecting every file"),
        ));
    }
    if everything || !gaps.problems.is_empty() {
        sets.push(FileSet::everything());
    }
    // Nothing is missing from a selection that already holds every file.
    if walked
        && analyzes_sources(view, from.nx_json)
        && !own.iter().chain(&sets).any(FileSet::selects_everything)
    {
        warnings.push(unanalyzable_warning(
            from.file,
            format!(
                "Nx also infers project dependencies from source imports, which task inputs \
                 never follow, so this selection can be incomplete; {}",
                view.import_remedy
            ),
        ));
    }
    sets
}

fn report_patterns(
    from: &Referencing<'_>,
    input: &str,
    matched: &Matched,
    gaps: &mut Gaps,
    warnings: &mut Vec<Warning>,
) {
    let file = from.file;
    for pattern in &matched.unreadable {
        if pattern.starts_with('!') {
            let message = format!(
                "Nx project pattern `{pattern}` in `{file}` cannot be read; ignoring the exclusion"
            );
            warnings.push(unanalyzable_warning(file, message));
        } else {
            gaps.problems
                .insert(format!("project pattern `{pattern}` cannot be read"));
        }
    }
    for (pattern, unread) in &matched.incomplete {
        if pattern.starts_with('!') {
            let message = format!(
                "Nx project pattern `{pattern}` in `{file}` may not exclude the project in \
                 `{unread}`, which cannot be read"
            );
            warnings.push(unanalyzable_warning(file, message));
        } else if !is_legacy_word(pattern) {
            gaps.problems.insert(format!(
                "project pattern `{pattern}` may also match the project in `{unread}`, which \
                 cannot be read"
            ));
        }
    }
    // Nx's old words for this project and its dependencies need not name a project.
    let unmatched: Vec<&String> = matched
        .unmatched
        .iter()
        .filter(|pattern| !is_legacy_word(pattern))
        .collect();
    for pattern in &unmatched {
        gaps.problems
            .insert(format!("project pattern `{pattern}` matches no project"));
    }
    if matched.projects.is_empty() && matched.unmatched.is_empty() && matched.unreadable.is_empty()
    {
        warnings.push(unanalyzable_warning(
            file,
            format!("Nx input `{input}` in `{file}` names no project"),
        ));
    }
}
