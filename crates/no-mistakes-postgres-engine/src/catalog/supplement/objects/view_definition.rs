use no_mistakes_postgres_sql::{erased_visit::VisitErased, idents::ident_key, SchemaState};
use sqlparser::{
    ast::{Query, Statement, Visitor},
    dialect::PostgreSqlDialect,
    parser::Parser,
};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

mod column_qualifiers;
mod enum_casts;
mod order;
mod relations;

pub(super) struct ViewDefinition<'a> {
    pub(super) definition: &'a str,
    pub(super) schema: &'a str,
    pub(super) state: &'a SchemaState,
    pub(super) pg_catalog_relations: Option<&'a BTreeSet<String>>,
}

impl PartialEq for ViewDefinition<'_> {
    fn eq(&self, other: &Self) -> bool {
        let left = Canonical::parse(
            self.definition,
            self.schema,
            self.state,
            self.pg_catalog_relations,
        );
        let right = Canonical::parse(
            other.definition,
            other.schema,
            other.state,
            other.pg_catalog_relations,
        );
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
    enum_literal_casts: BTreeSet<enum_casts::LiteralType>,
}

impl Canonical {
    fn parse(
        definition: &str,
        schema: &str,
        state: &SchemaState,
        pg_catalog_relations: Option<&BTreeSet<String>>,
    ) -> Self {
        let Some(mut statements) = parse_one(definition) else {
            return Self::unparsed(definition);
        };
        order::normalize_aliases(&mut statements);
        order::normalize_grouping(&mut statements);
        let cte_names = cte_names(&statements);
        relations::normalize(&mut statements, schema, pg_catalog_relations);
        let mut exact_statements = statements.clone();
        let enum_literal_casts = enum_casts::strip_contextual(
            &mut exact_statements,
            &mut statements,
            schema,
            state,
            &cte_names,
        );
        normalize_columns(&mut exact_statements);
        normalize_columns(&mut statements);
        Self {
            exact: exact_statements[0].to_string(),
            without_enum_literal_casts: statements[0].to_string(),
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

fn normalize_columns(statements: &mut [Statement]) {
    column_qualifiers::normalize(statements);
    order::normalize_inputs(statements);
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

#[cfg(test)]
mod coverage_tests;
