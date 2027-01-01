use super::{relative_slash_path, NoMistakesConfig, Path, PathBuf, Result, RuleDef};
use crate::{
    codebase::test_discovery::compile_project_filter, integration_tests::config::configured_project,
};
use std::collections::BTreeMap;

pub(super) fn warn(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    diagnosed: &BTreeMap<String, usize>,
    warnings: &mut Vec<String>,
) -> Result<()> {
    for (runner, names, policies) in [
        ("bun", &rule.tests.bun, &config.tests.bun.projects),
        ("vitest", &rule.tests.vitest, &config.tests.vitest.projects),
    ] {
        for name in names {
            let Some(project) = policies
                .get(name)
                .and_then(|policy| configured_project(root, name, policy))
            else {
                continue;
            };
            let filter = compile_project_filter(&project)?;
            let mut included = false;
            let selected = files.iter().any(|file| {
                let path = relative_slash_path(root, file);
                if !filter.includes(&path) {
                    return false;
                }
                included = true;
                !filter.excludes(&path)
            });
            // A planning warning cannot explain a rule match removed by an exclusion.
            let field = format!("tests.{runner}.projects.{name}.include");
            if selected || (!included && diagnosed.get(&field) == Some(&project.include.len())) {
                continue;
            }
            let id = rule.name.as_deref().unwrap_or(&rule.rule);
            warnings.push(format!(
                "{id}: tests.{runner} project {name} matches no files. Check {field} and exclude."
            ));
        }
    }
    Ok(())
}
