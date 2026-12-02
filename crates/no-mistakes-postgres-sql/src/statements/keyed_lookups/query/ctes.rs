mod recursive;
mod visitor;

use super::{walk_query, ScopeStack};
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use crate::idents::ident_key;
use crate::statement_facts::SqlDuplicateKeyedLookupFact;
use sqlparser::ast::{Cte, Expr, Query, SetExpr, Visitor, With};

pub(super) fn walk_reachable(
    query: &Query,
    zero_limit: bool,
    scopes: &mut ScopeStack,
    out: &mut Vec<SqlDuplicateKeyedLookupFact>,
) {
    if let Some(with) = &query.with {
        for index in reachable_ctes(query, with, zero_limit).into_iter().rev() {
            walk_query(&with.cte_tables[index].query, scopes, out);
        }
    }
}

pub(crate) fn reachable_ctes(query: &Query, with: &With, zero_limit: bool) -> Vec<usize> {
    let mut uses = RelationUses::default();
    if zero_limit {
        uses.frames.push(QueryUses::new(query, None));
        for definition in &with.cte_tables {
            let _ = definition.query.visit_erased(&mut uses);
        }
        let _ = query.limit_clause.visit_erased(&mut uses);
        let _ = query.fetch.visit_erased(&mut uses);
        let _ = uses.post_visit_query(query);
    } else {
        let _ = query.visit_erased(&mut uses);
    }
    uses.root_reachable
}

#[derive(Default)]
struct RelationUses {
    frames: Vec<QueryUses>,
    root_reachable: Vec<usize>,
    blocked_depth: usize,
    blocked_roots: FxHashSet<*const Expr>,
}

struct QueryUses {
    names: FxHashSet<String>,
    definitions: Vec<Definition>,
    parent_definition: Option<usize>,
    recursive: bool,
}

struct Definition {
    query: *const Query,
    name: String,
    forced: bool,
    names: FxHashSet<String>,
}

impl QueryUses {
    fn new(query: &Query, parent_definition: Option<usize>) -> Self {
        let definitions = query
            .with
            .iter()
            .flat_map(|with| &with.cte_tables)
            .map(Definition::new)
            .collect();
        Self {
            names: FxHashSet::default(),
            definitions,
            parent_definition,
            recursive: query.with.as_ref().is_some_and(|with| with.recursive),
        }
    }

    fn resolve(&mut self) -> Vec<usize> {
        if self.recursive {
            return self.resolve_recursive_demand();
        }
        let mut reachable = Vec::new();
        for (index, cte) in self.definitions.iter_mut().enumerate().rev() {
            if self.names.remove(&cte.name) || cte.forced {
                self.names.extend(std::mem::take(&mut cte.names));
                reachable.push(index);
            }
        }
        reachable
    }

    fn named_definition(&self, query: &Query) -> Option<usize> {
        let query = std::ptr::from_ref(query);
        self.definitions.iter().position(|cte| cte.query == query)
    }
}

impl Definition {
    fn new(cte: &Cte) -> Self {
        Self {
            query: std::ptr::from_ref(cte.query.as_ref()),
            name: ident_key(&cte.alias.name),
            forced: modifies_data(&cte.query),
            names: FxHashSet::default(),
        }
    }
}

fn modifies_data(query: &Query) -> bool {
    query
        .with
        .as_ref()
        .is_some_and(|with| with.cte_tables.iter().any(|cte| modifies_data(&cte.query)))
        || match query.body.as_ref() {
            SetExpr::Insert(_) | SetExpr::Update(_) | SetExpr::Delete(_) | SetExpr::Merge(_) => {
                true
            }
            SetExpr::Query(inner) => modifies_data(inner),
            _ => false,
        }
}
