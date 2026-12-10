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

pub(super) fn catalogs(
    root: &Path,
    config: &NoMistakesConfig,
    plan: &CheckFactPlan,
) -> Result<BTreeMap<String, BTreeSet<PathBuf>>> {
    let mut paths: BTreeMap<String, BTreeSet<PathBuf>> = BTreeMap::new();
    for id in [postgres_redundant_index::RULE_ID, "postgres-table-shape"] {
        for rule in config.rule_applications(id) {
            if id == postgres_redundant_index::RULE_ID {
                let options: postgres_redundant_index::Options = rule.try_rule_options()?;
                if !options.use_schema_catalog || !options.advise_narrower_partial_twins {
                    continue;
                }
            }
            let Some(path) = rule
                .options
                .get("schemaCatalogPath")
                .and_then(serde_yaml::Value::as_str)
                .filter(|path| !path.is_empty())
            else {
                continue;
            };
            let catalog = crate::codebase::postgres::normalize_schema_catalog_path(path)?;
            if plan
                .postgres_schema_catalog_paths
                .iter()
                .any(|planned| Path::new(planned) == catalog.as_path())
                && RulePathFilter::matches_path(root, config, rule, path)?
            {
                paths
                    .entry(id.to_string())
                    .or_default()
                    .insert(crate::config::resolve(root, &catalog));
            }
        }
    }
    Ok(paths)
}

#[derive(Default)]
pub(super) struct ObservedAdvisories {
    queues: BTreeSet<PathBuf>,
    directives: BTreeSet<PathBuf>,
    pub(super) incomplete_unused_directives: BTreeSet<PathBuf>,
    unused_directives_enabled: bool,
}

impl ObservedAdvisories {
    pub(super) fn covers(&self, kind: &str, path: &Path) -> Option<bool> {
        match kind {
            "queues-check" => Some(self.queues.contains(path)),
            "invalid-disable-directive" => Some(self.directives.contains(path)),
            "unused-disable-directive" => Some(
                self.unused_directives_enabled
                    && self.directives.contains(path)
                    && !self.incomplete_unused_directives.contains(path),
            ),
            _ => None,
        }
    }
}

impl BaselineCoverage {
    #[doc(hidden)]
    pub(in crate::check_ratchet) fn with_observed_advisories(
        mut self,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        deleted: &[PathBuf],
        session: &crate::codebase::analysis_session::AnalysisSession,
        directives: &crate::codebase::rules::disable_directive_audit::PreparedDisableDirectives,
    ) -> Result<Self> {
        if let Self::Complete { scopes, .. } = &mut self {
            scopes
                .runner_policy
                .set_directory_covered(session.runner_bare_required_covered());
            scopes.observed_advisories = ObservedAdvisories {
                queues: crate::queue::job_state_baseline_paths(
                    &scopes.root,
                    config,
                    files,
                    deleted,
                    session,
                ),
                directives: if config.only_rules_selected || !config.skipped_rules.is_empty() {
                    BTreeSet::new()
                } else {
                    directives.baseline_paths_with_deleted(config, deleted, session)?
                },
                unused_directives_enabled: config.report_unused_disable_directives
                    == crate::config::v2::DisableDirectivePolicy::Advise,
                incomplete_unused_directives: BTreeSet::new(),
            };
        }
        Ok(self)
    }
}

impl SqlScopes {
    pub(super) fn native_covers(
        &self,
        rule: Option<&str>,
        path: &Path,
        relative: &str,
        full: bool,
    ) -> bool {
        use crate::codebase::rules::postgres_unanalyzable_schema::uses_ddl_projection;
        if self.native_scopes_planned || !self.native.is_empty() {
            return self.native.iter().any(|scope| {
                rule.is_none_or(|rule| scope.rule_id == rule)
                    && (!full || !uses_ddl_projection(&scope.rule_id))
                    && scope.includes(path, relative)
            });
        }
        match rule {
            Some(rule) => self.rule_covers(rule, path),
            None => self.rules.iter().any(|(name, filters)| {
                name.starts_with("postgres-")
                    && (!full || !uses_ddl_projection(name))
                    && filters.iter().any(|filter| filter.is_match(path))
            }),
        }
    }
}

impl SqlScopes {
    pub(super) fn covers_advisory_profile(&self, profile: &str) -> Option<bool> {
        if let Some(file) = profile.strip_prefix(super::super::REQUIRED_PREDICATE_OWNER_PROFILE) {
            let path = no_mistakes_rule_kernel::baseline::relative_baseline_path(
                "baselineRatchet",
                "executor file",
                file,
            );
            return Some(path.is_ok_and(|path| {
                self.embedded_covers(
                    Some(crate::codebase::rules::postgres_required_predicates::RULE_ID),
                    &self.root.join(path),
                    file,
                )
            }));
        }
        profile
            .starts_with("allow-audit:")
            .then(|| self.allow_audits.contains(profile))
    }
}
