use super::{BaselineEntry, BaselineSite};
use crate::{
    codebase::{
        check_facts::CheckFactPlan,
        dependencies::extract::is_indexable,
        postgres_analysis::{
            identifier_plan::SqlIdentifierScan, options::EmbeddedSqlOptions,
            scans::EmbeddedSqlRuleScan,
        },
        rules::{
            path_filter::RulePathFilter,
            postgres_redundant_index::{self, RULE_ID as REDUNDANT_INDEX},
        },
    },
    config::v2::NoMistakesConfig,
};
use anyhow::Result;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

#[doc(hidden)]
pub enum BaselineCoverage {
    Incomplete,
    Complete { native_sql: bool, scopes: SqlScopes },
}

pub struct SqlScopes {
    root: PathBuf,
    max: BTreeMap<String, (EmbeddedSqlOptions, Vec<EmbeddedSqlRuleScan>)>,
    low: BTreeMap<String, Vec<SqlIdentifierScan>>,
    native: std::sync::Arc<Vec<crate::codebase::postgres_analysis::scans::NativeSqlRatchetScope>>,
    rules: BTreeMap<String, Vec<RulePathFilter>>,
    redundant_index_catalogs: BTreeSet<PathBuf>,
}

mod profile;
pub(crate) use profile::profile_id;

impl BaselineCoverage {
    pub fn planned(root: &Path, config: &NoMistakesConfig, plan: &CheckFactPlan) -> Result<Self> {
        let mut rules: BTreeMap<String, Vec<RulePathFilter>> = BTreeMap::new();
        for rule in config.rules.iter().filter(|rule| rule.enabled) {
            rules
                .entry(rule.rule.clone())
                .or_default()
                .push(RulePathFilter::new(root, config, rule)?);
        }
        Ok(Self::Complete {
            native_sql: plan.postgres_schema || plan.postgres_dml,
            scopes: SqlScopes {
                root: root.to_path_buf(),
                max: plan
                    .embedded_sql_rule_ids
                    .iter()
                    .map(|(profile, scans)| {
                        (profile_id(profile, false), (profile.clone(), scans.clone()))
                    })
                    .collect(),
                low: plan
                    .sql_identifier_profiles
                    .iter()
                    .map(|(profile, scans)| (profile_id(profile, true), scans.clone()))
                    .collect(),
                native: std::sync::Arc::clone(&plan.postgres_native_ratchet_scopes),
                rules,
                redundant_index_catalogs: redundant_index_catalogs(root, config, plan)?,
            },
        })
    }

    pub(super) fn retain_unchecked_profiles(
        &self,
        site: &BaselineSite,
        profiles: &mut BTreeSet<String>,
    ) {
        if let Self::Complete { scopes, .. } = self {
            let path = scopes.root.join(&site.file);
            profiles.retain(|profile| !scopes.profile_covers(profile, &path, &site.file));
        }
    }

    pub(super) fn checked(&self, entry: &BaselineEntry) -> bool {
        let Self::Complete { native_sql, scopes } = self else {
            return false;
        };
        let path = scopes.root.join(&entry.file);
        if entry.analysis_profiles.contains(super::NATIVE_FULL_PROFILE) {
            return *native_sql && scopes.native_covers(None, &path, &entry.file, true);
        }
        if !entry.analysis_profiles.is_empty() {
            return entry
                .analysis_profiles
                .iter()
                .any(|profile| scopes.profile_covers(profile, &path, &entry.file));
        }
        let kind = entry.kind.as_str();
        let advisory = kind.strip_prefix("advisory:");
        if advisory == Some(REDUNDANT_INDEX) && scopes.redundant_index_catalogs.contains(&path) {
            return true;
        }
        let postgres_advisory = kind.starts_with("advisory:postgres-");
        if (kind == "unanalyzable" || postgres_advisory)
            && Path::new(&entry.file)
                .extension()
                .is_some_and(|ext| ext == "sql")
        {
            *native_sql && scopes.native_covers(advisory, &path, &entry.file, false)
        } else if matches!(kind, "unanalyzable" | "unproven-query") || postgres_advisory {
            scopes.embedded_covers(advisory, &path, &entry.file)
        } else if let Some(rule) = advisory {
            scopes.rule_covers(rule, &path)
        } else {
            true
        }
    }
}

impl SqlScopes {
    fn profile_covers(&self, profile: &str, path: &Path, relative: &str) -> bool {
        self.max.get(profile).is_some_and(|(options, scans)| {
            scans
                .iter()
                .any(|scan| scan.includes_ratchet_site(options, path, relative))
        }) || (is_indexable(path)
            && self
                .low
                .get(profile)
                .is_some_and(|scans| scans.iter().any(|scan| scan.includes(&self.root, path))))
    }

    fn embedded_covers(&self, rule: Option<&str>, path: &Path, relative: &str) -> bool {
        self.max.values().any(|(options, scans)| {
            scans.iter().any(|scan| {
                rule.is_none_or(|rule| scan.rule_id == rule)
                    && scan.includes_ratchet_site(options, path, relative)
            })
        }) || (is_indexable(path)
            && self.low.values().flatten().any(|scan| {
                rule.is_none_or(|rule| scan.rule == rule) && scan.includes(&self.root, path)
            }))
    }

    fn native_covers(&self, rule: Option<&str>, path: &Path, relative: &str, full: bool) -> bool {
        use crate::codebase::rules::postgres_unanalyzable_schema::uses_ddl_projection;
        if !self.native.is_empty() {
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

    fn rule_covers(&self, rule: &str, path: &Path) -> bool {
        self.rules
            .get(rule)
            .is_some_and(|filters| filters.iter().any(|filter| filter.is_match(path)))
    }
}

fn redundant_index_catalogs(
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
