fn vitest_project_is_dominated(
    project: &VitestSetupProject,
    matched: &[&VitestSetupProject],
) -> bool {
    let Some(scope) = project.scope.as_deref() else {
        return false;
    };
    matched.iter().any(|other| {
        other.runner == project.runner
            && other.config != project.config
            && other
                .scope
                .as_deref()
                .is_some_and(|other_scope| vitest_scope_is_descendant(scope, other_scope))
    })
}

fn vitest_scope_is_descendant(ancestor: &str, descendant: &str) -> bool {
    let ancestor = if ancestor == "." { "" } else { ancestor };
    let descendant = if descendant == "." { "" } else { descendant };
    ancestor != descendant
        && if ancestor.is_empty() {
            !descendant.is_empty()
        } else {
            descendant
                .strip_prefix(ancestor)
                .is_some_and(|rest| rest.starts_with('/'))
        }
}

// A project with no additional targets contributes no edges. It can still
// suppress a parent config's edges for tests matched by both projects.
fn setup_owner_candidates<'a>(
    projects: &'a [VitestSetupProject],
    overrides: &[Option<ProjectOverrideSets<'_>>],
) -> Vec<(usize, &'a VitestSetupProject)> {
    let active = |index: usize, project: &VitestSetupProject| {
        overrides[index].as_ref().is_none_or(|sets| {
            !sets.default.is_empty() || sets.docblock.iter().any(|paths| !paths.is_empty())
        }) || !project.setups.is_empty()
            || !project.linked_tests.is_empty()
            || project.module_name_mapper.len() != 1
    };
    let contributing: Vec<_> = projects
        .iter()
        .enumerate()
        .filter(|(index, project)| active(*index, project))
        .collect();
    if contributing.is_empty() || contributing.len() == projects.len() {
        return contributing;
    }
    projects
        .iter()
        .enumerate()
        .filter(|(index, project)| {
            active(*index, project)
                || contributing
                    .iter()
                    .any(|(_, parent)| vitest_project_is_dominated(parent, &[*project]))
        })
        .collect()
}
