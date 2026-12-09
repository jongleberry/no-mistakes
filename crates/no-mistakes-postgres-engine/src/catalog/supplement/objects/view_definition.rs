use no_mistakes_postgres_sql::{
    erased_visit::VisitErased, erased_visit_fn, erased_visit_mut::VisitMutErased,
    idents::ident_key, SchemaState,
};
use sqlparser::{
    ast::{Expr, Query, SetExpr, Statement, TableFactor, Visitor, VisitorMut},
    dialect::PostgreSqlDialect,
    parser::Parser,
};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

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
        normalize_single_source_columns(&mut statements);
        let exact = statements[0].to_string();
        let mut stripped = statements.clone();
        let enum_literal_casts =
            enum_casts::strip_contextual(&mut stripped, schema, state, &cte_names);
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

fn normalize_single_source_columns(statements: &mut [Statement]) {
    struct Columns {
        sources: Vec<Option<String>>,
    }

    impl Columns {
        fn source(query: &Query) -> Option<String> {
            let SetExpr::Select(select) = query.body.as_ref() else {
                return None;
            };
            let [source] = select.from.as_slice() else {
                return None;
            };
            if !source.joins.is_empty() {
                return None;
            }
            let TableFactor::Table { name, alias, .. } = &source.relation else {
                return None;
            };
            alias
                .as_ref()
                .map(|alias| ident_key(&alias.name))
                .or_else(|| {
                    name.0
                        .last()
                        .and_then(|part| part.as_ident())
                        .map(ident_key)
                })
        }
    }

    impl VisitorMut for Columns {
        type Break = ();

        fn pre_visit_query(&mut self, query: &mut Query) -> ControlFlow<()> {
            self.sources.push(Self::source(query));
            ControlFlow::Continue(())
        }

        fn post_visit_query(&mut self, _query: &mut Query) -> ControlFlow<()> {
            self.sources.pop();
            ControlFlow::Continue(())
        }

        fn post_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
            let Some(source) = self.sources.last().and_then(Option::as_ref).cloned() else {
                return ControlFlow::Continue(());
            };
            let column = match expr {
                Expr::CompoundIdentifier(parts)
                    if parts.len() == 2
                        && ident_key(&parts[0]) == source
                        && ident_key(&parts[1]) != source =>
                {
                    Some(parts[1].clone())
                }
                _ => None,
            };
            if let Some(column) = column {
                *expr = Expr::Identifier(column);
            }
            ControlFlow::Continue(())
        }
    }

    let mut columns = Columns { sources: vec![] };
    for statement in statements {
        let _: ControlFlow<()> = statement.visit_mut_erased(&mut columns);
    }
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
