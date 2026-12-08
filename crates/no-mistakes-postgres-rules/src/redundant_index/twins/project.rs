use no_mistakes_postgres_engine::CatalogIndexInfo;
use no_mistakes_postgres_sql::{bound_expr, parse_postgres_expression, parse_postgres_sql};
use sqlparser::ast::Statement;
use std::collections::BTreeSet;

pub(super) struct Partial<'a> {
    pub index: &'a CatalogIndexInfo,
    pub key: (Vec<String>, BTreeSet<String>),
    pub conjuncts: BTreeSet<String>,
}

pub(super) fn project<'a>(index: &'a CatalogIndexInfo, predicate: &str) -> Option<Partial<'a>> {
    let predicate = parse_postgres_expression(predicate)?;
    let mut statements = parse_postgres_sql(&index.definition).ok()?.into_iter();
    let Statement::CreateIndex(definition) = statements.next()? else {
        return None;
    };
    if statements.next().is_some() || definition.columns.is_empty() {
        return None;
    }
    let mut conjuncts = Vec::new();
    bound_expr::conjuncts_of(&predicate, &mut conjuncts);
    Some(Partial {
        index,
        key: (
            definition.columns.iter().map(ToString::to_string).collect(),
            definition.include.iter().map(ToString::to_string).collect(),
        ),
        conjuncts: conjuncts.iter().map(ToString::to_string).collect(),
    })
}
