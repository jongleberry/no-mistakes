use super::NoMistakesConfig;
use anyhow::Result;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Options {
    helpers: Vec<String>,
    include: Vec<String>,
    exclude: Vec<String>,
}

pub fn helper_call_site_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let mut selected = Vec::new();
    for rule_id in [
        "postgres-lock-inventory",
        "postgres-lock-reason",
        "postgres-lock-written-rows-only",
    ] {
        for rule in config.rule_applications(rule_id) {
            let options: Options = rule.try_rule_options()?;
            let needs_owner = rule_id == "postgres-lock-written-rows-only"
                && matches!(
                    rule.options
                        .get("checks")
                        .and_then(|checks| checks.get("annotation-claims-lock"))
                        .and_then(|value| value.as_str()),
                    Some("advise" | "fail")
                );
            if options.helpers.is_empty() && !needs_owner {
                continue;
            }
            let paths = no_mistakes_core::codebase::rules::RuleGlobFilter::new(
                rule_id,
                &options.include,
                &options.exclude,
            )?;
            selected.extend(
                no_mistakes_core::codebase::rules::selected_rule_files(root, config, rule, files)?
                    .into_iter()
                    .filter(|path| {
                        no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
                    })
                    .filter(|path| {
                        paths.includes(&no_mistakes_core::codebase::ts_source::relative_slash_path(
                            root, path,
                        ))
                    }),
            );
        }
    }
    selected.sort();
    selected.dedup();
    Ok(selected)
}

#[doc(hidden)]
pub fn configure_lock_inventory_helper_call_sites(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &no_mistakes_core::codebase::ts_source::VisiblePathSnapshot,
    plan: &mut no_mistakes_core::codebase::check_facts::CheckFactPlan,
) -> Result<()> {
    let files = visible_paths.paths_for(root);
    plan.require_call_site_paths(&helper_call_site_files(root, config, &files)?);
    Ok(())
}
