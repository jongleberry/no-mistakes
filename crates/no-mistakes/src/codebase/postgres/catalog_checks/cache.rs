use super::{project::project, state::migration_state, *};
use std::collections::btree_map::Entry;

#[derive(Default)]
pub(super) struct Projections {
    pub(super) primary: Catalogs,
    pub(super) alternate: Catalogs,
    pub(super) paths: BTreeMap<String, Option<String>>,
    pub(super) partial: BTreeSet<String>,
    states: BTreeMap<Vec<String>, SchemaState>,
    keys: BTreeMap<Scope, Option<String>>,
    evidence: BTreeMap<String, Evidence>,
    alternate_evidence: BTreeMap<String, Evidence>,
}

impl Projections {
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
        let key = project(state, scope, input, reports)?.map(|projection| {
            let key = format!(
                ".no-mistakes/catalog-projections/{}.json",
                self.primary.len()
            );
            let path = (input.live.is_none() && !scope.path.is_empty()).then(|| scope.path.clone());
            self.paths.insert(key.clone(), path);
            self.evidence.insert(key.clone(), projection.evidence);
            self.primary.insert(key.clone(), projection.source);
            if let Some((catalog, evidence)) = projection.alternate {
                self.alternate.insert(key.clone(), catalog);
                self.alternate_evidence.insert(key.clone(), evidence);
            }
            key
        });
        Ok(entry.insert(key).clone())
    }

    pub(super) fn can_bind(&mut self, key: &str, rule: &RuleDef) -> bool {
        can_bind(
            &self.primary[key],
            self.evidence[key],
            key,
            rule,
            &mut self.partial,
        )
    }

    pub(super) fn index_state_complete(&self, key: &str) -> bool {
        self.evidence[key].database_indexes_complete
    }

    pub(super) fn can_bind_alternate(&mut self, key: &str, rule: &RuleDef) -> bool {
        self.alternate.get(key).is_some_and(|catalog| {
            can_bind(
                catalog,
                self.alternate_evidence[key],
                key,
                rule,
                &mut self.partial,
            )
        })
    }
}

fn can_bind(
    catalog: &SchemaCatalog,
    evidence: Evidence,
    key: &str,
    rule: &RuleDef,
    partial: &mut BTreeSet<String>,
) -> bool {
    if rule.rule == "postgres-redundant-index" && catalog.coverage() == CatalogCoverage::Partial {
        let has_usable_index = catalog.tables().any(|table| {
            table
                .indexes
                .iter()
                .any(|index| index.valid && index.ready && index.live)
        });
        if has_usable_index {
            partial.insert(key.to_owned());
        }
        return has_usable_index;
    }
    if scope::requires_database_indexes(&rule.rule) && !evidence.database_indexes_complete {
        return false;
    }
    match catalog.coverage() {
        CatalogCoverage::Complete => return true,
        CatalogCoverage::Ordering => {
            return matches!(
                rule.rule.as_str(),
                "postgres-conflict-ordering" | "postgres-lock-ordering"
            );
        }
        CatalogCoverage::Partial => {}
    }
    let local_columns = scope::local_column_rule(rule)
        || (rule.rule == "postgres-status-with-lifecycle-timestamps"
            && evidence.partitions_complete);
    if evidence.columns_complete && local_columns {
        partial.insert(key.to_owned());
        return true;
    }
    false
}
