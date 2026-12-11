use super::{Compiled, RULE_ID};
use crate::bounded_statements::bounded_view_selects;
use no_mistakes_postgres_engine::view_bounds::BOUNDED_VIEW_MARKER;
use no_mistakes_postgres_engine::{CatalogIndexInfo, CatalogObjectRef, CatalogView, SchemaCatalog};
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

pub fn evaluate(
    compiled: &Compiled,
    catalog: &SchemaCatalog,
    message: Option<&str>,
) -> Vec<RuleFinding> {
    let problems: BTreeMap<_, _> = catalog
        .views()
        .map(|view| (view.name.as_str(), OnceLock::new()))
        .collect();
    let views: Vec<_> = catalog.views().filter(|view| view.materialized).collect();
    let findings_by_view: Vec<Vec<RuleFinding>> = views
        .par_iter()
        .map(|view| {
            let mut messages = index_problems(catalog, view, compiled.additional);
            expand(
                &view.name,
                catalog,
                &problems,
                compiled,
                &mut Vec::new(),
                &mut messages,
            );
            messages
                .into_iter()
                .map(|message| {
                    catalog.schema_finding(
                        RULE_ID,
                        &compiled.path,
                        &CatalogObjectRef::MaterializedView(view.name.clone()),
                        &message,
                    )
                })
                .collect()
        })
        .collect();
    let findings = findings_by_view.into_iter().flatten().collect();
    let mut findings = compiled.allow.clone().apply(&compiled.path, findings);
    if !catalog.from_migrations() && views.iter().any(|view| view.indexes.is_none()) {
        findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: compiled.path.clone(),
            line: 1,
            message: format!(
                "{}: catalog lacks materialized-view index data; regenerate it with `no-mistakes postgres catalog --coverage complete` before checking view indexes",
                compiled.path
            ),
            import: None,
            target: None,
        });
    }
    if let Some(prefix) = message {
        for finding in &mut findings {
            finding.message = format!("{prefix} {}", finding.message);
        }
    }
    findings
}

pub fn usable(index: &CatalogIndexInfo) -> bool {
    index.valid && index.ready && index.live
}

fn index_problems(catalog: &SchemaCatalog, view: &CatalogView, minimum: u64) -> BTreeSet<String> {
    let mut messages = BTreeSet::new();
    let Some(indexes) = &view.indexes else {
        return messages;
    };
    let indexes: Vec<_> = indexes
        .iter()
        .filter(|index| {
            usable(index) || catalog.migration_view_index_usable(&view.name, &index.name)
        })
        .collect();
    let unique = indexes.iter().any(|index| {
        index.unique
            && index.immediate
            && index.predicate.is_none()
            && !index.keys.is_empty()
            && index.keys.iter().all(|key| key.column.is_some())
    });
    if !unique {
        messages.insert(
            "missing a usable, nonpartial unique index on plain columns; add one to support REFRESH MATERIALIZED VIEW CONCURRENTLY"
                .to_string(),
        );
    }
    let additional = indexes.len().saturating_sub(usize::from(unique)) as u64;
    if additional < minimum {
        messages.insert(format!(
            "has {additional} additional indexes, needs at least {minimum}; add read indexes for ranking queries"
        ));
    }
    messages
}

#[derive(Default)]
struct Problems {
    messages: BTreeSet<String>,
    views: BTreeSet<String>,
    unbounded: BTreeSet<String>,
}

fn definition_problems(
    compiled: &Compiled,
    catalog: &SchemaCatalog,
    view: &CatalogView,
) -> Problems {
    let mut problems = Problems::default();
    if catalog.from_migrations() && view.definition.is_empty() && view.materialized {
        return problems;
    }
    let selects = match bounded_view_selects(view, &compiled.functions, catalog) {
        Ok(selects) => selects,
        Err(error) => {
            problems.messages.insert(format!(
                "cannot analyze definition: {error}; rewrite it as a supported static SELECT so refresh work is bounded, or allow this materialized view with a reason"
            ));
            return problems;
        }
    };
    for select in selects {
        for relation in &select.relations {
            if let Some(view) = catalog.view_relation(&relation.table) {
                problems.views.insert(view.name.clone());
                continue;
            }
            let table = catalog.bounded_relation(&relation.table);
            if compiled.base_tables.iter().any(|entry| {
                table.is_some_and(|table| {
                    catalog
                        .bounded_relation(&entry.table)
                        .is_some_and(|allowed| allowed.name == table.name)
                })
            }) {
                continue;
            }
            let bounded = relation
                .constrained_columns
                .iter()
                .any(|column| column == BOUNDED_VIEW_MARKER);
            if !bounded {
                problems.unbounded.insert(relation.table.clone());
            }
        }
    }
    problems
}

fn expand(
    name: &str,
    catalog: &SchemaCatalog,
    problems: &BTreeMap<&str, OnceLock<Problems>>,
    compiled: &Compiled,
    path: &mut Vec<String>,
    messages: &mut BTreeSet<String>,
) {
    if path.iter().any(|ancestor| ancestor == name) {
        messages.insert(format!(
            "cannot prove bounded definition through recursive view {name}; rewrite it statically or allow this materialized view with a reason"
        ));
        return;
    }
    path.push(name.to_string());
    if let Some((view, cell)) = catalog
        .view_relation(name)
        .and_then(|view| problems.get(view.name.as_str()).map(|cell| (view, cell)))
    {
        let problem = cell.get_or_init(|| definition_problems(compiled, catalog, view));
        messages.extend(problem.messages.iter().cloned());
        let via = if path.len() > 1 {
            format!(" via view {}", path[1..].join(" -> view "))
        } else {
            String::new()
        };
        for table in &problem.unbounded {
            messages.insert(format!(
                "unbounded base table {table}{via}; add a configured window-function predicate on a key or a scalar range on an indexed column, or allowBaseTables with a reason to bound refresh work"
            ));
        }
        for child in &problem.views {
            if catalog.view_relation(child).is_some() {
                expand(child, catalog, problems, compiled, path, messages);
            }
        }
    }
    path.pop();
}
