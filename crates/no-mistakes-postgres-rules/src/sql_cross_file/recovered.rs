use no_mistakes_postgres_sql::erased_visit::VisitErased;
use sqlparser::ast::{ObjectName, ObjectNamePart, Visitor};
use std::ops::ControlFlow;
pub fn classify_sql(
    text: &str,
    holes: &[(String, Option<String>)],
    rule_id: &str,
) -> (Vec<String>, bool) {
    let Ok(statements) = no_mistakes_postgres_engine::parse_postgres_sql(text) else {
        return (Vec::new(), true);
    };
    // Literal marker-looking table names cannot manufacture an interpolation.
    if holes.is_empty() {
        return (Vec::new(), false);
    }
    let mut relations = Relations::default();
    for statement in statements {
        let _ = statement.visit_erased(&mut relations);
    }
    let mut unknown = false;
    let mut sources = std::collections::BTreeSet::new();
    for (placeholder, source) in holes {
        if !relations
            .names
            .iter()
            .any(|name| name.contains(placeholder))
        {
            continue;
        }
        if rule_id == "postgres-no-unbounded-sql-identifier"
            && relations.names.iter().any(|name| name == placeholder)
        {
            if let Some(source) = source {
                sources.insert(source.clone());
                continue;
            }
        }
        unknown = true;
    }
    (sources.into_iter().collect(), unknown)
}

#[derive(Default)]
pub(super) struct Relations {
    pub(super) names: Vec<String>,
}
impl Visitor for Relations {
    type Break = ();
    fn pre_visit_relation(&mut self, relation: &ObjectName) -> ControlFlow<()> {
        self.names
            .extend(relation.0.iter().filter_map(|part| match part {
                ObjectNamePart::Identifier(id) => Some(id.value.clone()),
                _ => None,
            }));
        ControlFlow::Continue(())
    }
}
#[cfg(test)]
mod tests;
