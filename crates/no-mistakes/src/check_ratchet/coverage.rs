use super::{BaselineEntry, BaselineSite};
use crate::{
    codebase::{
        check_facts::CheckFactPlan,
        dependencies::extract::is_indexable,
        postgres_analysis::{
            identifier_plan::SqlIdentifierScan, options::EmbeddedSqlOptions,
            scans::EmbeddedSqlRuleScan,
        },
        rules::{path_filter::RulePathFilter, test_no_duplicate_bodies},
    },
    config::v2::NoMistakesConfig,
};
use anyhow::Result;
use no_mistakes_rule_kernel::check_ratchet::Coverage;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
#[doc(hidden)]
pub enum BaselineCoverage {
    Incomplete,
    Complete {
        native_sql: bool,
        scopes: Box<SqlScopes>,
    },
}

pub struct SqlScopes {
    root: PathBuf,
    max: BTreeMap<String, (EmbeddedSqlOptions, Vec<EmbeddedSqlRuleScan>)>,
    low: BTreeMap<String, Vec<SqlIdentifierScan>>,
    native: std::sync::Arc<Vec<crate::codebase::postgres_analysis::scans::NativeSqlRatchetScope>>,
    rules: BTreeMap<String, Vec<RulePathFilter>>,
    native_scopes_planned: bool,
    catalogs: BTreeMap<String, BTreeSet<PathBuf>>,
    observed_advisories: advisory_scope::ObservedAdvisories,
    external_tests: ProjectPaths,
    no_empty: advisory_scope::NoEmptyScope,
    runner_policy: runner_scope::RunnerPolicyScope,
    allow_audits: BTreeSet<String>,
}
use test_no_duplicate_bodies::project_paths::ProjectPaths;
mod advisory_scope;
mod profile;
mod runner_scope;
pub(crate) use profile::{annotation_head_profile_id, profile_id};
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
            scopes: Box::new(SqlScopes {
                root: root.to_path_buf(),
                max: profile::embedded_sql_scopes(plan),
                low: plan
                    .sql_identifier_profiles
                    .iter()
                    .map(|(profile, scans)| (profile_id(profile, true), scans.clone()))
                    .collect(),
                native: std::sync::Arc::clone(&plan.postgres_native_ratchet_scopes),
                native_scopes_planned: plan.baseline_ratchet,
                rules,
                catalogs: advisory_scope::catalogs(root, config, plan)?,
                observed_advisories: Default::default(),
                external_tests: ProjectPaths::new(root, config),
                no_empty: advisory_scope::NoEmptyScope::new(root, config)?,
                runner_policy: runner_scope::RunnerPolicyScope::new(root, config)?,
                allow_audits: crate::codebase::rules::allow_audit::baseline_profiles(root, config),
            }),
        })
    }

    pub fn set_runner_directory_covered(&mut self, covered: bool) {
        if let Self::Complete { scopes, .. } = self {
            scopes.runner_policy.set_directory_covered(covered);
        }
    }
    #[doc(hidden)]
    pub fn set_incomplete_unused_directive_paths(&mut self, paths: BTreeSet<PathBuf>) {
        if let Self::Complete { scopes, .. } = self {
            // Stored fingerprints cannot identify the target rule of an unmatched directive.
            scopes.observed_advisories.incomplete_unused_directives = paths;
        }
    }

    pub(super) fn checked(&self, entry: &BaselineEntry) -> bool {
        let Self::Complete { native_sql, scopes } = self else {
            return false;
        };
        let Some(path) = scopes
            .external_tests
            .resolve(&scopes.root, &entry.kind, &entry.file)
        else {
            return false;
        };
        if !entry.analysis_profiles.is_empty() {
            return entry
                .analysis_profiles
                .iter()
                .all(|profile| scopes.profile_covers(profile, &path, &entry.file));
        }
        let kind = entry.kind.as_str();
        let advisory = kind.strip_prefix("advisory:");
        if advisory.is_some_and(|rule| {
            scopes
                .catalogs
                .get(rule)
                .is_some_and(|catalogs| catalogs.contains(&path))
        }) {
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

impl Coverage for BaselineCoverage {
    fn is_complete(&self) -> bool {
        matches!(self, Self::Complete { .. })
    }

    fn retain_unchecked_profiles(&self, site: &BaselineSite, profiles: &mut BTreeSet<String>) {
        if let Self::Complete { scopes, .. } = self {
            let path = scopes.root.join(&site.file);
            profiles.retain(|profile| !scopes.profile_covers(profile, &path, &site.file));
        }
    }

    fn retain_unchecked_entry(&self, entry: &mut BaselineEntry) -> bool {
        if self.checked(entry) {
            return false;
        }
        if let Self::Complete { scopes, .. } = self {
            let path = scopes.root.join(&entry.file);
            entry
                .analysis_profiles
                .retain(|profile| !scopes.profile_covers(profile, &path, &entry.file));
        }
        true
    }
}

impl SqlScopes {
    fn profile_covers(&self, profile: &str, path: &Path, relative: &str) -> bool {
        if let Some(covered) = self.covers_advisory_profile(profile) {
            return covered;
        }
        if profile == super::NATIVE_FULL_PROFILE {
            return self.native_covers(None, path, relative, true);
        }
        self.max.get(profile).is_some_and(|(options, scans)| {
            scans
                .iter()
                .any(|scan| scan.includes_ratchet_site(options, path, relative))
        }) || (is_indexable(path)
            && self.low.get(profile).is_some_and(|scans| {
                scans
                    .iter()
                    .any(|scan| scan.covers_ratchet(&self.root, path))
            }))
    }

    fn embedded_covers(&self, rule: Option<&str>, path: &Path, relative: &str) -> bool {
        self.max.values().any(|(options, scans)| {
            scans.iter().any(|scan| {
                rule.is_none_or(|rule| scan.rule_id == rule)
                    && scan.includes_ratchet_site(options, path, relative)
            })
        }) || (is_indexable(path)
            && self.low.values().flatten().any(|scan| {
                rule.is_none_or(|rule| scan.rule == rule) && scan.covers_ratchet(&self.root, path)
            }))
    }

    fn rule_covers(&self, rule: &str, path: &Path) -> bool {
        if let Some(covered) = self.observed_advisories.covers(rule, path) {
            return covered;
        }
        if rule == crate::codebase::rules::no_empty_or_comments_only_files::RULE_ID {
            return self.no_empty.includes(&self.root, path);
        }
        if rule == crate::codebase::rules::github_actions_runner_policy::RULE_ID {
            return self.runner_policy.includes(&self.root, path);
        }
        self.rules
            .get(rule)
            .is_some_and(|filters| filters.iter().any(|filter| filter.is_match(path)))
    }
}
