use super::{project::project, state::migration_state, *};
use crate::codebase::rules::catalog_rule::{
    catalog_rule_spec, CatalogCoverageRequirement, CatalogRuleSpec,
};
use std::collections::btree_map::Entry;

#[derive(Default)]
pub(super) struct Projections {
    pub(super) primary: Catalogs,
    pub(super) alternate: Catalogs,
    pub(super) paths: BTreeMap<String, Option<String>>,
    pub(super) partial: BTreeSet<String>,
    pub(super) alternate_partial: BTreeSet<String>,
    fallback_keys: BTreeMap<String, String>,
    states: BTreeMap<Vec<String>, SchemaState>,
    runtime_tables: RuntimeTablePatterns,
    keys: BTreeMap<Scope, Option<String>>,
    evidence: BTreeMap<String, Evidence>,
    alternate_evidence: BTreeMap<String, Evidence>,
}

impl Projections {
    pub(super) fn with_runtime_tables(runtime_tables: RuntimeTablePatterns) -> Self {
        Self {
            runtime_tables,
            ..Self::default()
        }
    }
    pub(super) fn prepare(
        &mut self,
        scope: Scope,
        input: ProjectInput<'_>,
        facts: &CheckFactMap,
        reports: &mut Reports,
    ) -> Result<Option<String>> {
        let entry = match self.keys.entry(scope) {
            Entry::Occupied(entry) => return Ok(entry.get().clone()),
            Entry::Vacant(entry) => entry,
        };
        let scope = entry.key();
        let state = migration_state(input.root, facts, &mut self.states, &scope.migrations)?;
        let key = project(state, scope, input, reports)?.map(|mut projection| {
            projection.bind_runtime_tables(&self.runtime_tables);
            let key = format!(
                ".no-mistakes/catalog-projections/{}.json",
                self.primary.len()
            );
            let path = (input.live.is_none() && !scope.path.is_empty()).then(|| scope.path.clone());
            self.paths.insert(key.clone(), path.clone());
            self.evidence.insert(key.clone(), projection.evidence);
            self.primary.insert(key.clone(), projection.source);
            if let Some((catalog, evidence)) = projection.fallback {
                let fallback_key = format!(
                    ".no-mistakes/catalog-projections/{}-catalogued.json",
                    self.primary.len()
                );
                self.paths.insert(fallback_key.clone(), path);
                self.evidence.insert(fallback_key.clone(), evidence);
                self.primary.insert(fallback_key.clone(), catalog);
                self.fallback_keys.insert(key.clone(), fallback_key);
            }
            if let Some((catalog, evidence)) = projection.alternate {
                self.alternate.insert(key.clone(), catalog);
                self.alternate_evidence.insert(key.clone(), evidence);
            }
            key
        });
        Ok(entry.insert(key).clone())
    }

    pub(super) fn migration_statements(
        &self,
        patterns: &[String],
    ) -> &[no_mistakes_postgres_engine::OpaqueSchemaStatement] {
        self.states
            .get(patterns)
            .map_or(&[], |state| &state.opaque_statements)
    }

    pub(super) fn can_bind(&mut self, key: &str, rule: &RuleDef) -> bool {
        let spec = catalog_rule_spec(&rule.rule);
        can_bind(
            &self.primary[key],
            self.evidence[key],
            key,
            rule,
            spec,
            &mut self.partial,
        )
    }

    pub(super) fn can_bind_fallback(&mut self, key: &str, rule: &RuleDef) -> Option<String> {
        let fallback_key = self.fallback_keys.get(key)?.clone();
        self.can_bind(&fallback_key, rule).then_some(fallback_key)
    }

    pub(super) fn report_partial_evidence(&self, key: &str, rule: &RuleDef, reports: &mut Reports) {
        report_partial_for_evidence(self.evidence[key], rule, reports);
        super::report::lock_evidence(&self.primary[key], rule, reports);
        super::report::view_evidence(reports, &self.primary[key], rule);
    }

    pub(super) fn report_alternate_partial_evidence(
        &self,
        key: &str,
        rule: &RuleDef,
        reports: &mut Reports,
    ) {
        report_partial_for_evidence(self.alternate_evidence[key], rule, reports);
        super::report::lock_evidence(&self.alternate[key], rule, reports);
        super::report::view_evidence(reports, &self.alternate[key], rule);
    }

    pub(super) fn has_alternate(&self, key: &str) -> bool {
        self.alternate.contains_key(key)
    }

    pub(super) fn can_bind_alternate(&mut self, key: &str, rule: &RuleDef) -> bool {
        let spec = catalog_rule_spec(&rule.rule);
        self.alternate.get(key).is_some_and(|catalog| {
            can_bind(
                catalog,
                self.alternate_evidence[key],
                key,
                rule,
                spec,
                &mut self.alternate_partial,
            )
        })
    }
}

fn report_partial_for_evidence(evidence: Evidence, rule: &RuleDef, reports: &mut Reports) {
    let spec = catalog_rule_spec(&rule.rule);
    match spec.coverage {
        CatalogCoverageRequirement::LocalColumnsUnlessForeignKeys
            if rule.options.get("foreignKeys").is_none() && !evidence.columns_complete =>
        {
            reports.warnings.insert("postgres-column-naming checked available columns; some PostgreSQL column inventories are unavailable".into());
        }
        CatalogCoverageRequirement::UsableIndexes if !evidence.database_indexes_complete => {
            reports.partial_indexes();
        }
        _ => {}
    }
}

fn can_bind(
    catalog: &SchemaCatalog,
    evidence: Evidence,
    key: &str,
    rule: &RuleDef,
    spec: CatalogRuleSpec,
    partial: &mut BTreeSet<String>,
) -> bool {
    if spec.coverage == CatalogCoverageRequirement::UsableIndexes
        && (!evidence.database_indexes_complete || catalog.coverage() == CatalogCoverage::Partial)
    {
        let has_usable_index = catalog.tables().any(|table| {
            table
                .indexes
                .iter()
                .any(|index| index.state_unobserved || (index.valid && index.ready && index.live))
        });
        if has_usable_index {
            partial.insert(key.to_owned());
        }
        return has_usable_index;
    }
    if spec.requires_database_indexes && !evidence.database_indexes_complete {
        return rule.rule == "postgres-lock-ordering"
            && catalog.is_migration_only()
            && evidence.query_schema_complete;
    }
    match catalog.coverage() {
        CatalogCoverage::Complete => return true,
        CatalogCoverage::Ordering => {
            return matches!(
                spec.coverage,
                CatalogCoverageRequirement::Ordering | CatalogCoverageRequirement::LockProofs
            );
        }
        CatalogCoverage::Partial => {}
    }
    let satisfied = match spec.coverage {
        CatalogCoverageRequirement::LocalColumnsUnlessForeignKeys => {
            rule.options.get("foreignKeys").is_none()
                && catalog.tables().any(|table| !table.columns.is_empty())
        }
        CatalogCoverageRequirement::CompleteColumnsAndPartitions => {
            evidence.columns_complete && evidence.partitions_complete
        }
        CatalogCoverageRequirement::SupplementalKeys => evidence.supplemental_keys_complete,
        CatalogCoverageRequirement::CompleteColumns => evidence.query_columns_complete,
        CatalogCoverageRequirement::CompletePartitions => evidence.partitions_complete,
        CatalogCoverageRequirement::QuerySchema => evidence.query_schema_complete,
        CatalogCoverageRequirement::MigrationObjects | CatalogCoverageRequirement::LockProofs => {
            true
        }
        CatalogCoverageRequirement::Complete
        | CatalogCoverageRequirement::Ordering
        | CatalogCoverageRequirement::UsableIndexes => false,
    };
    if satisfied {
        partial.insert(key.to_owned());
        return true;
    }
    false
}
