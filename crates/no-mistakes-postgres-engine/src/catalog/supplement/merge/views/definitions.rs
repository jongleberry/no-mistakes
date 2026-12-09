use crate::catalog::snapshot::SnapshotView;
use no_mistakes_postgres_sql::{erased_visit_mut::VisitMutErased, idents::ident_key};
use sqlparser::ast::{ObjectName, ObjectNamePart, Query, VisitorMut};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(super) fn columns_reconciled(
    projected_definition: Option<&String>,
    observed: &SnapshotView,
    schema: &str,
) -> bool {
    projected_definition
        .is_none_or(|definition| definitions_match(definition, &observed.definition, schema))
}

pub(super) fn definitions_match(migration: &str, observed: &str, schema: &str) -> bool {
    migration == observed
        || parse_query(migration)
            .zip(parse_query(observed))
            .is_some_and(|(mut migration, mut observed)| {
                let _ = migration.visit_mut_erased(&mut StripSchema::new(schema));
                let _ = observed.visit_mut_erased(&mut StripSchema::new(schema));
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

struct StripSchema<'a> {
    schema: &'a str,
    cte_scopes: Vec<BTreeSet<String>>,
}

impl<'a> StripSchema<'a> {
    fn new(schema: &'a str) -> Self {
        Self {
            schema,
            cte_scopes: Vec::new(),
        }
    }
}

impl VisitorMut for StripSchema<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &mut Query) -> ControlFlow<()> {
        let names = query
            .with
            .as_ref()
            .map(|with| {
                with.cte_tables
                    .iter()
                    .map(|cte| ident_key(&cte.alias.name))
                    .collect()
            })
            .unwrap_or_default();
        self.cte_scopes.push(names);
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _query: &mut Query) -> ControlFlow<()> {
        self.cte_scopes.pop();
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
            && !bare.starts_with("pg_")
            && !self.cte_scopes.iter().any(|scope| scope.contains(&bare))
    }
}
