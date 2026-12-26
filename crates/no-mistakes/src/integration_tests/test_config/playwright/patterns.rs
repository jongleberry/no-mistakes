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

pub(super) fn storage_state(
    project: &super::BrowserSetting,
    root: &super::BrowserSetting,
) -> Option<(String, bool)> {
    use super::BrowserSetting::{Inherit, Missing, Override};
    let setting = match project {
        Inherit | Missing | super::BrowserSetting::Unknown(_) => root,
        _ => project,
    };
    match setting {
        Override(path) => path.clone().map(|path| (path, !project.is_unknown())),
        _ => None,
    }
}

pub(in crate::integration_tests) struct PlaywrightProject {
    pub(super) storage_state: Option<(String, bool)>,
    pub(super) dependencies: Vec<Option<String>>,
    pub(super) policy_name: Option<String>,
    pub(super) runner_project_arg: Option<String>,
    pub(super) config_dir: std::path::PathBuf,
    pub(super) test_dir: String,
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
