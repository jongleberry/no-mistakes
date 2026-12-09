use super::system_relations::is_pg_catalog_relation;
use crate::catalog::snapshot::SnapshotView;
use no_mistakes_postgres_sql::{erased_visit_mut::VisitMutErased, idents::ident_key};
use sqlparser::ast::{
    Expr, Ident, ObjectName, ObjectNamePart, Query, Select, SelectItem, VisitorMut,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

pub(super) fn columns_reconciled(
    projected_definition: Option<&String>,
    observed: &SnapshotView,
    schema: &str,
    pg_catalog_relations: Option<&BTreeSet<String>>,
) -> bool {
    projected_definition.is_none_or(|definition| {
        definitions_match(
            definition,
            &observed.definition,
            schema,
            pg_catalog_relations,
        )
    })
}

pub(super) fn definitions_match(
    migration: &str,
    observed: &str,
    schema: &str,
    pg_catalog_relations: Option<&BTreeSet<String>>,
) -> bool {
    migration == observed
        || parse_query(migration)
            .zip(parse_query(observed))
            .is_some_and(|(mut migration, mut observed)| {
                let _ =
                    migration.visit_mut_erased(&mut StripSchema::new(schema, pg_catalog_relations));
                let _ =
                    observed.visit_mut_erased(&mut StripSchema::new(schema, pg_catalog_relations));
                migration.to_string() == observed.to_string()
            })
}

fn parse_query(definition: &str) -> Option<Query> {
    let mut statements = crate::parse_postgres_sql(definition).ok()?.into_iter();
    let Some(sqlparser::ast::Statement::Query(query)) = statements.next() else {
        return None;
    };
    if statements.next().is_some() {
        return None;
    }
    Some(*query)
}

struct Scope {
    bindings: BTreeSet<String>,
    definitions: BTreeMap<usize, String>,
}

struct StripSchema<'a> {
    schema: &'a str,
    pg_catalog_relations: Option<&'a BTreeSet<String>>,
    cte_scopes: Vec<Scope>,
}

impl<'a> StripSchema<'a> {
    fn new(schema: &'a str, pg_catalog_relations: Option<&'a BTreeSet<String>>) -> Self {
        Self {
            schema,
            pg_catalog_relations,
            cte_scopes: Vec::new(),
        }
    }
}

impl VisitorMut for StripSchema<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &mut Query) -> ControlFlow<()> {
        let definitions: BTreeMap<_, _> = query
            .with
            .iter()
            .flat_map(|with| &with.cte_tables)
            .map(|cte| {
                (
                    cte.query.as_ref() as *const Query as usize,
                    ident_key(&cte.alias.name),
                )
            })
            .collect();
        let mut bindings = BTreeSet::new();
        if query.with.as_ref().is_some_and(|with| with.recursive) {
            bindings.extend(definitions.values().cloned());
        }
        self.cte_scopes.push(Scope {
            bindings,
            definitions,
        });
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, query: &mut Query) -> ControlFlow<()> {
        self.cte_scopes.pop();
        if let Some(parent) = self.cte_scopes.last_mut() {
            if let Some(name) = parent
                .definitions
                .get(&(query as *const Query as usize))
                .cloned()
            {
                parent.bindings.insert(name);
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &mut Select) -> ControlFlow<()> {
        let projection = std::mem::take(&mut select.projection);
        select.projection = projection.into_iter().map(normalize_select_item).collect();
        ControlFlow::Continue(())
    }

    fn pre_visit_ident(&mut self, ident: &mut Ident) -> ControlFlow<()> {
        normalize_ident(ident);
        ControlFlow::Continue(())
    }

    fn pre_visit_relation(&mut self, name: &mut ObjectName) -> ControlFlow<()> {
        if name.0.len() == 2 && self.can_strip(name) {
            name.0.remove(0);
        }
        ControlFlow::Continue(())
    }
}

impl StripSchema<'_> {
    fn can_strip(&self, name: &ObjectName) -> bool {
        let schema_matches = matches!(&name.0[0], ObjectNamePart::Identifier(ident) if ident_key(ident) == self.schema);
        let bare = match &name.0[1] {
            ObjectNamePart::Identifier(ident) => ident_key(ident),
            _ => return false,
        };
        schema_matches
            && !self.is_pg_catalog_relation(&bare)
            && !self
                .cte_scopes
                .iter()
                .any(|scope| scope.bindings.contains(&bare))
    }

    fn is_pg_catalog_relation(&self, name: &str) -> bool {
        self.pg_catalog_relations.map_or_else(
            || is_pg_catalog_relation(name),
            |relations| relations.contains(name),
        )
    }
}

fn normalize_select_item(item: SelectItem) -> SelectItem {
    match item {
        SelectItem::ExprWithAlias { expr, alias } if redundant_alias(&expr, &alias) => {
            SelectItem::UnnamedExpr(expr)
        }
        item => item,
    }
}

fn redundant_alias(expr: &Expr, alias: &Ident) -> bool {
    let column = match expr {
        Expr::Identifier(ident) => Some(ident),
        Expr::CompoundIdentifier(parts) => parts.last(),
        _ => None,
    };
    column.is_some_and(|column| ident_key(column) == ident_key(alias))
}

fn normalize_ident(ident: &mut Ident) {
    if ident.quote_style.is_none() {
        ident.value = ident.value.to_lowercase();
    } else if redundant_quotes(&ident.value) {
        ident.quote_style = None;
    }
}

fn redundant_quotes(value: &str) -> bool {
    let mut chars = value.chars();
    let valid_start = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c == '_');
    valid_start
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '$')
}
