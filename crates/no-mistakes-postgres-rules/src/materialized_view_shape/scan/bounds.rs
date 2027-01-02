use super::{
    AllowUsage, AtomicBool, BTreeMap, BTreeSet, CatalogView, Compiled, OnceLock, Ordering,
    SchemaCatalog,
};
use crate::bounded_statements::bounded_view_selects;
use no_mistakes_postgres_engine::view_bounds::BOUNDED_VIEW_MARKER;

#[derive(Default)]
pub(super) struct Problems {
    messages: BTreeSet<String>,
    incomplete: bool,
    views: BTreeSet<String>,
    unbounded: BTreeSet<String>,
}

fn definition_problems(
    compiled: &Compiled,
    catalog: &SchemaCatalog,
    view: &CatalogView,
) -> Problems {
    let mut problems = Problems::default();
    if catalog.from_migrations() && view.definition.is_empty() {
        problems.incomplete = true;
        if !view.materialized {
            let gap = catalog
                .migration_view_definition_gap(&view.name)
                .unwrap_or("definition unavailable");
            problems.messages.insert(format!(
                "cannot analyze ordinary view {} ({gap}); supply the missing migration or a complete schema catalog to prove refresh bounds", view.name
            ));
        }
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

#[derive(Default)]
pub(super) struct ViewMessages {
    pub(super) proven: BTreeSet<String>,
    pub(super) uncertain: BTreeSet<String>,
}

pub(super) struct ViewBounds<'a> {
    pub(super) catalog: &'a SchemaCatalog,
    pub(super) problems: &'a BTreeMap<&'a str, OnceLock<Problems>>,
    pub(super) compiled: &'a Compiled,
    pub(super) base_usage: Option<&'a AllowUsage>,
    pub(super) incomplete: &'a AtomicBool,
}

impl ViewBounds<'_> {
    pub(super) fn expand(&self, name: &str, path: &mut Vec<String>, messages: &mut ViewMessages) {
        if path.iter().any(|ancestor| ancestor == name) {
            self.incomplete.store(true, Ordering::Relaxed);
            messages.uncertain.insert(format!(
            "cannot prove bounded definition through recursive view {name}; rewrite it statically or allow this materialized view with a reason"
        ));
            return;
        }
        path.push(name.to_string());
        if let Some((view, cell)) = self.catalog.view_relation(name).and_then(|view| {
            self.problems
                .get(view.name.as_str())
                .map(|cell| (view, cell))
        }) {
            let problem =
                cell.get_or_init(|| definition_problems(self.compiled, self.catalog, view));
            if problem.incomplete || !problem.messages.is_empty() {
                self.incomplete.store(true, Ordering::Relaxed);
            }
            messages.uncertain.extend(problem.messages.iter().cloned());
            let via = if path.len() > 1 {
                format!(" via view {}", path[1..].join(" -> view "))
            } else {
                String::new()
            };
            for table in &problem.unbounded {
                let resolved = self.catalog.bounded_relation(table);
                let matches = self.compiled.base_tables.iter().map(|entry| {
                    resolved.is_some_and(|table| {
                        self.catalog
                            .bounded_relation(&entry.table)
                            .is_some_and(|allowed| allowed.name == table.name)
                    })
                });
                let allowed = match self.base_usage {
                    Some(usage) => usage.suppress(matches),
                    None => matches.into_iter().any(|matched| matched),
                };
                if allowed {
                    continue;
                }
                let messages = if resolved.is_some() {
                    &mut messages.proven
                } else {
                    self.incomplete.store(true, Ordering::Relaxed);
                    &mut messages.uncertain
                };
                messages.insert(format!(
                    "unbounded base table {table}{via}; in the SELECT that reads {table} in {name}, add a configured window-function predicate on a leading key column or a scalar range on the leading column of a nonpartial B-tree index, or use allowBaseTables with a reason"
                ));
            }
            for child in &problem.views {
                if self.catalog.view_relation(child).is_some() {
                    self.expand(child, path, messages);
                }
            }
        }
        path.pop();
    }
}
