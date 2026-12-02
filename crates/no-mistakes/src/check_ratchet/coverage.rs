use super::{fingerprint, BaselineEntry};
use crate::{
    codebase::{
        check_facts::CheckFactPlan,
        postgres_analysis::{
            identifier_plan::SqlIdentifierScan, options::EmbeddedSqlOptions,
            scans::EmbeddedSqlRuleScan,
        },
        rules::path_filter::RulePathFilter,
    },
    config::v2::NoMistakesConfig,
};
use anyhow::Result;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[doc(hidden)]
pub enum BaselineCoverage {
    Incomplete,
    Complete { native_sql: bool, scopes: SqlScopes },
}

pub struct SqlScopes {
    root: PathBuf,
    max: BTreeMap<String, Vec<EmbeddedSqlRuleScan>>,
    low: BTreeMap<String, Vec<SqlIdentifierScan>>,
    native: std::sync::Arc<Vec<crate::codebase::postgres_analysis::scans::NativeSqlRatchetScope>>,
    rules: BTreeMap<String, Vec<RulePathFilter>>,
}

pub(crate) fn profile_id(profile: &EmbeddedSqlOptions, low_effort: bool) -> String {
    let mode = if low_effort { "low" } else { "max" };
    fingerprint([mode, &format!("{profile:?}")])
}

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
                    .map(|(profile, scans)| (profile_id(profile, false), scans.clone()))
                    .collect(),
                low: plan
                    .sql_identifier_profiles
                    .iter()
                    .map(|(profile, scans)| (profile_id(profile, true), scans.clone()))
                    .collect(),
                native: std::sync::Arc::clone(&plan.postgres_native_ratchet_scopes),
                rules,
            },
        })
    }

    pub(super) fn checked(&self, entry: &BaselineEntry) -> bool {
        let Self::Complete { native_sql, scopes } = self else {
            return false;
        };
        let path = scopes.root.join(&entry.file);
        if !entry.analysis_profiles.is_empty() {
            return entry.analysis_profiles.iter().all(|profile| {
                scopes.max.get(profile).is_some_and(|scans| {
                    scans
                        .iter()
                        .any(|scan| scan.includes_ratchet_site(&path, &entry.file))
                }) || scopes.low.get(profile).is_some_and(|scans| {
                    scans.iter().any(|scan| scan.includes(&scopes.root, &path))
                })
            });
        }
        let kind = entry.kind.as_str();
        let postgres_advisory = kind.starts_with("advisory:postgres-");
        if (kind == "unanalyzable" || postgres_advisory)
            && Path::new(&entry.file)
                .extension()
                .is_some_and(|ext| ext == "sql")
        {
            *native_sql && scopes.native_covers(kind.strip_prefix("advisory:"), &path, &entry.file)
        } else if matches!(kind, "unanalyzable" | "unproven-query") || postgres_advisory {
            scopes.embedded_covers(kind.strip_prefix("advisory:"), &path, &entry.file)
        } else if let Some(rule) = kind.strip_prefix("advisory:") {
            scopes.rule_covers(rule, &path)
        } else {
            true
        }
    }
}

impl SqlScopes {
    fn embedded_covers(&self, rule: Option<&str>, path: &Path, relative: &str) -> bool {
        self.max.values().flatten().any(|scan| {
            rule.is_none_or(|rule| scan.rule_id == rule)
                && scan.includes_ratchet_site(path, relative)
        }) || self.low.values().flatten().any(|scan| {
            rule.is_none_or(|rule| scan.rule == rule) && scan.includes(&self.root, path)
        })
    }

    fn native_covers(&self, rule: Option<&str>, path: &Path, relative: &str) -> bool {
        if !self.native.is_empty() {
            return self.native.iter().any(|scope| {
                rule.is_none_or(|rule| scope.rule_id == rule) && scope.includes(path, relative)
            });
        }
        match rule {
            Some(rule) => self.rule_covers(rule, path),
            None => self.rules.iter().any(|(name, filters)| {
                name.starts_with("postgres-") && filters.iter().any(|filter| filter.is_match(path))
            }),
        }
    }

    fn rule_covers(&self, rule: &str, path: &Path) -> bool {
        self.rules
            .get(rule)
            .is_some_and(|filters| filters.iter().any(|filter| filter.is_match(path)))
    }
}
