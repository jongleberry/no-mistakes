use super::Options;
use crate::codebase::playwright_facts::test_patterns::Patterns;
use crate::integration_tests::project_config::prefix_globs;
use std::path::Path;

pub(super) fn materialize_patterns(
    root: &Path,
    test_dir: &Path,
    patterns: &Patterns,
    visible: &crate::fx::PathSet,
    include: bool,
) -> Vec<String> {
    let mut globs = patterns.globs.clone();
    if include && !patterns.warnings.is_empty() {
        // Reserve index zero for discovery only. Later matches prove inclusion.
        globs.insert(0, "**/*".to_string());
    }
    // Playwright matches a pattern as written, so "./x" matches nothing there.
    // An ignore must stay so here, or it drops specs that Playwright runs.
    if !include {
        globs.retain(|glob| !glob.starts_with("./"));
    }
    let mut result = prefix_globs(root, test_dir, &globs);
    if patterns.regexes.is_empty() {
        return result;
    }
    let mut matched = visible
        .iter()
        .filter(|path| path.starts_with(test_dir) && patterns.regex_matches(path))
        .map(|path| globset::escape(&crate::codebase::ts_source::relative_slash_path(root, path)))
        .collect::<Vec<_>>();
    matched.sort();
    result.extend(matched);
    result
}

pub(super) fn effective(
    root: &super::Options,
    test_match: Option<Patterns>,
    test_ignore: Option<Patterns>,
    directory_unknown: bool,
    unproved_binding: bool,
) -> (Patterns, Patterns) {
    // Root discovery can recover the first argument of a merged defineConfig.
    // Later arguments may override either matcher, even in a named project.
    if directory_unknown && unproved_binding {
        return (super::projects::default_test_match(), Patterns::default());
    }
    let include = test_match
        .or_else(|| root.test_match.clone())
        .unwrap_or_else(super::projects::default_test_match);
    let ignore = Patterns::project_ignore(root.test_ignore.clone(), test_ignore, directory_unknown);
    (include, ignore)
}

pub(in crate::integration_tests) struct PlaywrightProject {
    pub(super) storage_state: Option<(Vec<String>, bool)>,
    pub(super) policy_name: Option<String>,
    pub(super) runner_project_arg: Option<String>,
    pub(super) name_unresolved: bool,
    pub(super) config_dir: std::path::PathBuf,
    pub(super) test_dir: String,
    pub(super) dependencies: Vec<Option<String>>,
    pub(super) test_match: Patterns,
    pub(super) test_ignore: Patterns,
    pub(super) directory_unknown: bool,
    pub(super) deadlines: crate::integration_tests::types::DeclaredDeadlines,
}

// Only a closed array with provable names can rule out a missing policy.
// In particular a computed name can stand for any selected project.
pub(super) fn literal_names(root: &oxc_ast::ast::ObjectExpression<'_>) -> bool {
    use crate::playwright::playwright_config::ast_nav::{lookup, Property};
    use oxc_ast::ast::Expression;
    let bindings = Default::default();
    let Property::Value(property, _) = lookup(root, &bindings, "projects") else {
        return false;
    };
    let Expression::ArrayExpression(array) = property.value.get_inner_expression() else {
        return false;
    };
    array.elements.iter().all(|element| {
        let Some(Expression::ObjectExpression(project)) = element.as_expression() else { return false };
        matches!(lookup(project, &bindings, "name"), Property::Value(name, _) if matches!(name.value, Expression::StringLiteral(_)))
    })
}

pub(super) const DEFAULT_TEST_MATCH: &[&str] = &[
    "**/*.spec.ts",
    "**/*.spec.tsx",
    "**/*.spec.js",
    "**/*.spec.jsx",
    "**/*.spec.mts",
    "**/*.spec.cts",
    "**/*.spec.mjs",
    "**/*.spec.cjs",
    "**/*.test.ts",
    "**/*.test.tsx",
    "**/*.test.js",
    "**/*.test.jsx",
    "**/*.test.mts",
    "**/*.test.cts",
    "**/*.test.mjs",
    "**/*.test.cjs",
];

pub(super) fn merge_project(
    config_dir: &Path,
    root: &Options,
    project: Option<Options>,
    directory_unknown: bool,
    unproved_binding: bool,
) -> PlaywrightProject {
    let has_project = project.is_some();
    let project = project.unwrap_or_default();
    let runner_project_arg = project.name.clone();
    let mut deadlines = if has_project { &project } else { root }.deadlines.clone();
    if has_project {
        let path = root
            .deadlines
            .case
            .as_ref()
            .map(|declaration| declaration.path.clone())
            .unwrap_or_default();
        deadlines.inherit_missing(
            &root.deadlines,
            crate::integration_tests::types::DeadlineInheritance {
                path,
                project: project.name.clone(),
            },
        );
    }
    let (test_match, test_ignore) = effective(
        root,
        project.test_match,
        project.test_ignore,
        directory_unknown,
        unproved_binding,
    );
    PlaywrightProject {
        dependencies: project.dependencies.unwrap_or_default(),
        policy_name: project.name.or_else(|| root.name.clone()),
        runner_project_arg,
        name_unresolved: project.name_unresolved,
        storage_state: project.storage_state.effective(&root.storage_state),
        deadlines,
        config_dir: config_dir.to_path_buf(),
        test_dir: project
            .test_dir
            .or_else(|| root.test_dir.clone())
            .unwrap_or_else(|| ".".to_string()),
        test_match,
        test_ignore,
        directory_unknown,
    }
}

pub(super) fn record_selection(
    selection: &mut crate::codebase::testing_analysis::integration::PlaywrightSelection,
    project: &PlaywrightProject,
    test_ignore: Patterns,
) {
    use crate::codebase::playwright_facts::test_patterns::PatternOptions;
    use crate::codebase::testing_analysis::integration::PlaywrightSelectionProject;
    selection.projects.push(PlaywrightSelectionProject {
        name: project.policy_name.clone(),
        directory: (!project.directory_unknown).then(|| project.test_dir(&selection.root)),
        patterns: PatternOptions {
            test_match: project.test_match.clone(),
            test_ignore,
        },
    });
}

impl super::ParsedPlaywrightConfig {
    pub(super) fn set_declared_names(
        &mut self,
        uncertain: bool,
        has_unresolved: bool,
        unknown_dir: bool,
    ) {
        self.declared_project_names = self
            .projects
            .iter()
            .filter_map(|p| p.runner_project_arg.clone())
            .collect();
        self.declared_names_complete = !uncertain
            && !has_unresolved
            && !unknown_dir
            && self.projects.iter().all(|p| !p.name_unresolved);
    }
}
