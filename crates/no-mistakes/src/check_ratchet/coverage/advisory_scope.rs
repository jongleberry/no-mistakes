use super::*;
use crate::codebase::rules::{
    no_empty_or_comments_only_files as no_empty, postgres_redundant_index,
    target_roots::{file_allowed_by_roots_and_skip, target_roots_with_inferred},
};

pub(super) struct NoEmptyScope {
    skip: std::collections::HashSet<String>,
    applications: Vec<NoEmptyApplication>,
}

struct NoEmptyApplication {
    roots: Vec<PathBuf>,
    filter: RulePathFilter,
    extensions: Vec<String>,
}

impl NoEmptyScope {
    pub(super) fn new(root: &Path, config: &NoMistakesConfig) -> Result<Self> {
        let mut inferred = Default::default();
        let mut applications = Vec::new();
        for rule in config.rule_applications(no_empty::RULE_ID) {
            let options: no_empty::Options = rule.try_rule_options()?;
            applications.push(NoEmptyApplication {
                roots: target_roots_with_inferred(root, config, rule, &mut inferred),
                filter: RulePathFilter::new(root, config, rule)?,
                extensions: no_empty::effective_extensions(&options)
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
            });
        }
        Ok(Self {
            skip: config.filesystem.skip_directories.iter().cloned().collect(),
            applications,
        })
    }

    pub(super) fn includes(&self, root: &Path, path: &Path) -> bool {
        let skip = self.skip.iter().map(String::as_str).collect();
        let relative = crate::codebase::ts_source::relative_slash_path(root, path);
        self.applications.iter().any(|app| {
            app.filter.is_match(path)
                && file_allowed_by_roots_and_skip(root, &skip, path, &app.roots)
                && app
                    .extensions
                    .iter()
                    .any(|extension| relative.ends_with(extension))
        })
    }
}

pub(super) fn redundant_index_catalogs(
    root: &Path,
    config: &NoMistakesConfig,
    plan: &CheckFactPlan,
) -> Result<BTreeSet<PathBuf>> {
    let mut paths = BTreeSet::new();
    for rule in config.rule_applications(REDUNDANT_INDEX) {
        let options: postgres_redundant_index::Options = rule.try_rule_options()?;
        if !options.use_schema_catalog
            || !options.advise_narrower_partial_twins
            || options.schema_catalog_path.is_empty()
        {
            continue;
        }
        let catalog =
            crate::codebase::postgres::normalize_schema_catalog_path(&options.schema_catalog_path)?;
        if plan
            .postgres_schema_catalog_paths
            .iter()
            .any(|planned| Path::new(planned) == catalog.as_path())
            && RulePathFilter::matches_path(root, config, rule, &options.schema_catalog_path)?
        {
            paths.insert(root.join(catalog));
        }
    }
    Ok(paths)
}
