//! Which rule entries read a Jest config, and what each loses without its matcher.

use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::Path;

const UNCHECKED: &str = "tests that only it names may not be checked";
const UNMOCKED: &str = "the mocks of its setup files may not apply to the tests it names";

/// `None` when no entry reads a matcher of `folder`. An entry with `include`
/// replaces the matchers as its selection, so it only needs them to give the
/// tests of this config their setup files.
pub(super) fn lost(
    root: &Path,
    config: &NoMistakesConfig,
    folder: Option<&Path>,
    has_setups: bool,
) -> Option<&'static str> {
    let rules = config.rule_applications(super::super::super::RULE_ID);
    if rules.is_empty() {
        return Some(UNCHECKED);
    }
    let mut readers = rules
        .iter()
        .filter(|rule| {
            super::super::project_setups::rule_selects_all_runners(config, rule)
                && reaches(root, config, rule, folder)
        })
        .peekable();
    readers.peek()?;
    if readers.any(|rule| rule.include.is_empty()) {
        return Some(UNCHECKED);
    }
    has_setups.then_some(UNMOCKED)
}

/// An entry with `projects` reads the matchers of a folder inside a project
/// root or around one. A folder that is not known may be either.
fn reaches(root: &Path, config: &NoMistakesConfig, rule: &RuleDef, folder: Option<&Path>) -> bool {
    let normalize = no_mistakes_core::codebase::ts_resolver::normalize_path;
    let Some(folder) = folder.map(normalize) else {
        return true;
    };
    rule.projects.is_empty()
        || rule.projects.iter().any(|name| {
            config.projects.get(name).is_some_and(|project| {
                let project_root = project.root.as_deref().unwrap_or(".").trim_matches('/');
                let project_root = no_mistakes_core::config::resolve(root, Path::new(project_root));
                let project_root = normalize(&project_root);
                folder.starts_with(&project_root) || project_root.starts_with(&folder)
            })
        })
}
