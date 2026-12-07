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

    pub(super) fn report_partial_evidence(&self, key: &str, rule: &RuleDef, reports: &mut Reports) {
        let evidence = self.evidence[key];
        if scope::local_column_rule(rule) && !evidence.columns_complete {
            reports.warnings.insert("postgres-column-naming checked available columns; some PostgreSQL column inventories are unavailable".into());
        }
        if rule.rule == "postgres-redundant-index" && !evidence.database_indexes_complete {
            reports.partial_indexes();
        }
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
    if rule.rule == "postgres-redundant-index"
        && (!evidence.database_indexes_complete || catalog.coverage() == CatalogCoverage::Partial)
    {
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
                "postgres-conflict-ordering"
                    | "postgres-lock-ordering"
                    | "postgres-lock-written-rows-only"
                    | "postgres-no-generated-column-writes"
            );
        }
        CatalogCoverage::Partial => {}
    }
    let has_local_columns =
        scope::local_column_rule(rule) && catalog.tables().any(|table| !table.columns.is_empty());
    let has_lifecycle_facts = rule.rule == "postgres-status-with-lifecycle-timestamps"
        && evidence.columns_complete
        && evidence.partitions_complete;
    let has_key_facts =
        rule.rule == "postgres-key-column-types" && evidence.supplemental_keys_complete;
    if has_local_columns || has_lifecycle_facts || has_key_facts {
        partial.insert(key.to_owned());
        return true;
    }
    false
}

pub(super) fn retain_syntax_shapes(rule: &mut RuleDef) -> bool {
    if rule.rule != "postgres-sql-shape-policy" {
        return false;
    }
    let Some(shapes) = rule
        .options
        .get("bannedShapes")
        .and_then(serde_yaml::Value::as_sequence)
    else {
        return false;
    };
    let shapes: Vec<_> = shapes
        .iter()
        .filter(|shape| {
            shape.as_str().is_some_and(|shape| {
                !crate::codebase::rules::postgres_sql_shape_policy::catalog_shapes_configured(&[
                    shape.to_owned(),
                ])
            })
        })
        .cloned()
        .collect();
    if shapes.is_empty() {
        return false;
    }
    rule.options["bannedShapes"] = serde_yaml::Value::Sequence(shapes);
    rule.options["schemaCatalogPath"] = serde_yaml::Value::String(String::new());
    true
}

pub(super) const LOCK_EVIDENCE_WARNING: &str = "postgres-lock-written-rows-only skipped enabled rewrite checks because PostgreSQL row-security evidence is unavailable; supply --connection-env or schemaCatalogPath";

pub(super) fn missing_lock_rewrite_evidence(rule: &RuleDef) -> bool {
    rule.rule == "postgres-lock-written-rows-only"
        && rule.options.get("checks").is_some_and(|checks| {
            ["redundant-subquery-lock", "prelock-to-read-prior-value"]
                .iter()
                .any(|name| {
                    checks
                        .get(*name)
                        .and_then(serde_yaml::Value::as_str)
                        .is_some_and(|mode| mode != "ignore")
                })
        })
}

pub(super) fn warn_missing_function_inventory(
    rule: &RuleDef,
    static_only: bool,
    reports: &mut Reports,
) {
    if static_only
        && rule.rule == "postgres-object-naming"
        && rule.options.get("patterns").is_some_and(|patterns| {
            patterns.get("function").is_some() || patterns.get("triggerFunction").is_some()
        })
    {
        reports.warnings.insert("postgres-object-naming cannot inspect function names from migration replay; supply --connection-env (connectionEnv in the Node API) or schemaCatalogPath".into());
    }
}
