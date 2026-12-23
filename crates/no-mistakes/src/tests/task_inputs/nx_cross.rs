//! The inputs Nx hashes from other projects: `^name`, `{ "input", "projects" }` and
//! `"dependencies": true`. Whatever cannot be resolved selects every file, and warns.

use super::nx_expand::is_legacy_word;
use super::nx_graph::{dependencies, Gaps};
use super::nx_in_project::in_project;
use super::nx_project_patterns::{matching, Matched};
use super::nx_referencing::{analyzes_sources, referencing_node, Referencing};
use super::patterns::FileSet;
use super::{unanalyzable_warning, TaskInputView};
use crate::tests::Warning;
use std::collections::BTreeSet;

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
    warnings: &mut Vec<Warning>,
) -> Vec<FileSet> {
    if cross.is_empty() {
        return Vec::new();
    }
    let nodes = view.nx_projects();
    let start = referencing_node(view, nodes, from);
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
                let found = dependencies(nodes, start, &mut gaps);
                wanted.extend(found.into_iter().map(|index| (index, input.clone())));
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
                        let found = dependencies(nodes, &nodes[index], &mut gaps);
                        wanted.extend(found.into_iter().map(|found| (found, input.clone())));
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
    if walked && analyzes_sources(view, from.nx_json) {
        warnings.push(unanalyzable_warning(
            from.file,
            "Nx also infers project dependencies from source imports, which are not followed, so \
             this selection can be incomplete; declare them in `implicitDependencies` or \
             `package.json`",
        ));
    }
    for kept in &gaps.kept {
        warnings.push(unanalyzable_warning(
            from.file,
            format!("{kept}; ignoring the exclusion"),
        ));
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
