use crate::catalog::snapshot::SnapshotView;
use no_mistakes_postgres_sql::{erased_visit_mut::VisitMutErased, idents::ident_key};
use sqlparser::ast::{ObjectName, ObjectNamePart, VisitorMut};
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
        || canonical_definition(migration, schema)
            .zip(canonical_definition(observed, schema))
            .is_some_and(|(migration, observed)| migration == observed)
}

fn canonical_definition(definition: &str, schema: &str) -> Option<String> {
    let mut statements = crate::parse_postgres_sql(definition).ok()?.into_iter();
    let Some(sqlparser::ast::Statement::Query(query)) = statements.next() else {
        return None;
    };
    if statements.next().is_some() {
        return None;
    }
    let mut query = query;
    let _ = query.visit_mut_erased(&mut StripSchema(schema));
    Some(query.to_string())
}

struct StripSchema<'a>(&'a str);

impl VisitorMut for StripSchema<'_> {
    type Break = ();

    fn pre_visit_relation(&mut self, name: &mut ObjectName) -> ControlFlow<()> {
        if name.0.len() > 1
            && matches!(&name.0[0], ObjectNamePart::Identifier(ident) if ident_key(ident) == self.0)
        {
            name.0.remove(0);
        }
        ControlFlow::Continue(())
    }
}
