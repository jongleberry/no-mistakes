use super::{is_indexable, EmbeddedSqlOptions, Path, SqlScopes};
use crate::codebase::rules::postgres_unanalyzable_schema::uses_ddl_projection;

impl SqlScopes {
    // A baseline stores a rule, file and opaque fingerprint. A deferred
    // table check cannot prove an old site in that file stale.
    pub(super) fn shape_deferred(&self, entry: &super::BaselineEntry) -> bool {
        entry.kind == "advisory:postgres-table-shape"
            && self
                .deferred_shapes
                .as_ref()
                .is_some_and(|gaps| gaps.deferred_shapes.contains(&entry.file))
    }

    pub(super) fn profile_covers(
        &self,
        kind: &str,
        profile: &str,
        path: &Path,
        relative: &str,
    ) -> bool {
        if let Some(covered) = self.covers_advisory_profile(kind, profile) {
            return covered;
        }
        if profile == super::super::NATIVE_FULL_PROFILE {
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

    pub(super) fn embedded_covers(&self, rule: Option<&str>, path: &Path, relative: &str) -> bool {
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

    pub(super) fn embedded_options_for(&self, rule: &str) -> Vec<&EmbeddedSqlOptions> {
        self.max
            .values()
            .filter(|(_, scans)| scans.iter().any(|scan| scan.rule_id == rule))
            .map(|(options, _)| options)
            .collect()
    }

    pub(super) fn recovered_ownerless_covers(
        &self,
        rule: &str,
        path: &Path,
        fingerprint: &str,
    ) -> bool {
        self.recovered_ownerless.contains(&(
            rule.to_owned(),
            crate::codebase::ts_resolver::normalize_path(path),
            fingerprint.to_owned(),
        ))
    }

    pub(super) fn rule_covers(&self, rule: &str, path: &Path) -> bool {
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

    pub(super) fn native_covers(
        &self,
        rule: Option<&str>,
        path: &Path,
        relative: &str,
        full: bool,
    ) -> bool {
        if self.native_scopes_planned || !self.native.is_empty() {
            return self.native.iter().any(|scope| {
                rule.is_none_or(|rule| scope.rule_id == rule)
                    && (!full || !uses_ddl_projection(&scope.rule_id))
                    && scope.includes(path, relative)
            });
        }
        if !path.extension().is_some_and(|ext| ext == "sql") {
            return false;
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

    fn covers_advisory_profile(&self, kind: &str, profile: &str) -> Option<bool> {
        let owner = profile
            .strip_prefix(super::super::REQUIRED_PREDICATE_OWNER_PROFILE)
            .map(|file| {
                (
                    Some(crate::codebase::rules::postgres_required_predicates::RULE_ID),
                    file,
                )
            })
            .or_else(|| {
                profile
                    .strip_prefix(super::super::SQL_ADVISORY_OWNER_PROFILE)
                    .map(|file| (kind.strip_prefix("advisory:"), file))
            });
        if let Some((rule, file)) = owner {
            let path = no_mistakes_rule_kernel::baseline::relative_baseline_path(
                "baselineRatchet",
                "executor file",
                file,
            );
            return Some(
                path.is_ok_and(|path| self.embedded_covers(rule, &self.root.join(path), file)),
            );
        }
        profile
            .starts_with("allow-audit:")
            .then(|| self.allow_audits.contains(profile))
    }
}
