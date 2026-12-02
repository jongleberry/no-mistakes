use super::{fingerprint, BaselineEntry};
use crate::codebase::{
    check_facts::CheckFactPlan,
    postgres_analysis::{
        identifier_plan::SqlIdentifierScan, options::EmbeddedSqlOptions, scans::EmbeddedSqlRuleScan,
    },
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[doc(hidden)]
pub enum BaselineCoverage {
    Incomplete,
    Complete {
        embedded_sql: bool,
        native_sql: bool,
        scopes: SqlScopes,
    },
}

pub struct SqlScopes {
    root: PathBuf,
    max: BTreeMap<String, Vec<EmbeddedSqlRuleScan>>,
    low: BTreeMap<String, Vec<SqlIdentifierScan>>,
}

pub(crate) fn profile_id(profile: &EmbeddedSqlOptions, low_effort: bool) -> String {
    let mode = if low_effort { "low" } else { "max" };
    fingerprint([mode, &format!("{profile:?}")])
}

impl BaselineCoverage {
    pub fn planned(root: &Path, plan: &CheckFactPlan) -> Self {
        Self::Complete {
            embedded_sql: plan.embedded_sql || !plan.sql_identifier_profiles.is_empty(),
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
            },
        }
    }

    pub(super) fn checked(&self, entry: &BaselineEntry) -> bool {
        let Self::Complete {
            embedded_sql,
            native_sql,
            scopes,
        } = self
        else {
            return false;
        };
        if !entry.analysis_profiles.is_empty() {
            let path = scopes.root.join(&entry.file);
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
            *native_sql
        } else if matches!(kind, "unanalyzable" | "unproven-query") || postgres_advisory {
            *embedded_sql
        } else {
            true
        }
    }
}
