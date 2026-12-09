use no_mistakes_postgres_sql::{
    erased_visit::VisitErased, erased_visit_fn, idents::ident_key, SchemaState,
};
use sqlparser::{
    ast::{Query, Statement, Visitor},
    dialect::PostgreSqlDialect,
    parser::Parser,
};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

mod column_qualifiers;
mod enum_casts;

pub(super) struct ViewDefinition<'a> {
    pub(super) definition: &'a str,
    pub(super) schema: &'a str,
    pub(super) state: &'a SchemaState,
}

impl PartialEq for ViewDefinition<'_> {
    fn eq(&self, other: &Self) -> bool {
        let left = Canonical::parse(self.definition, self.schema, self.state);
        let right = Canonical::parse(other.definition, other.schema, other.state);
        left.exact == right.exact
            || (left.enum_literal_casts.is_empty() != right.enum_literal_casts.is_empty()
                && left.without_enum_literal_casts == right.without_enum_literal_casts)
    }
}

impl serde::Serialize for ViewDefinition<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.definition)
    }
}

struct Canonical {
    exact: String,
    without_enum_literal_casts: String,
    enum_literal_casts: BTreeSet<(String, String)>,
}

impl Canonical {
    fn parse(definition: &str, schema: &str, state: &SchemaState) -> Self {
        let Some(mut statements) = parse_one(definition) else {
            return Self::unparsed(definition);
        };
        let cte_names = cte_names(&statements);
        strip_schema_relations(&mut statements, schema, &cte_names);
        let mut exact_statements = statements.clone();
        column_qualifiers::normalize(&mut exact_statements);
        let exact = exact_statements[0].to_string();
        let mut stripped = statements;
        let enum_literal_casts =
            enum_casts::strip_contextual(&mut stripped, schema, state, &cte_names);
        column_qualifiers::normalize(&mut stripped);
        Self {
            exact,
            without_enum_literal_casts: stripped[0].to_string(),
            enum_literal_casts,
        }
    }

    fn unparsed(definition: &str) -> Self {
        let definition = definition.trim().to_string();
        Self {
            exact: definition.clone(),
            without_enum_literal_casts: definition,
            enum_literal_casts: BTreeSet::new(),
        }
    }
}

fn parse_one(definition: &str) -> Option<Vec<Statement>> {
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, definition).ok()?;
    (statements.len() == 1).then_some(statements)
}

fn cte_names(statements: &[Statement]) -> BTreeSet<String> {
    struct Names(BTreeSet<String>);
    impl Visitor for Names {
        type Break = ();
        fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
            if let Some(with) = &query.with {
                self.0
                    .extend(with.cte_tables.iter().map(|cte| ident_key(&cte.alias.name)));
            }
            ControlFlow::Continue(())
        }
    }
    let mut names = Names(BTreeSet::new());
    for statement in statements {
        let _: ControlFlow<()> = statement.visit_erased(&mut names);
    }
    names.0
}

fn strip_schema_relations(
    statements: &mut [Statement],
    schema: &str,
    cte_names: &BTreeSet<String>,
) {
    for statement in statements {
        let _: ControlFlow<()> = erased_visit_fn::visit_relations_mut(statement, |name| {
            let shadowed = name
                .0
                .last()
                .and_then(|part| part.as_ident())
                .is_some_and(|part| cte_names.contains(&ident_key(part)));
            if !shadowed
                && name.0.len() > 1
                && name
                    .0
                    .first()
                    .and_then(|part| part.as_ident())
                    .is_some_and(|part| ident_key(part) == schema)
            {
                name.0.remove(0);
            }
            ControlFlow::Continue(())
        });
    }
}

#[cfg(test)]
mod coverage_tests;
