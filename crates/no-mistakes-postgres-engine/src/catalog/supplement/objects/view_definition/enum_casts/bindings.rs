use no_mistakes_postgres_sql::{erased_visit::VisitErased, idents::ident_key, SchemaState};
use sqlparser::ast::{ObjectName, Statement, TableFactor, Visitor};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

pub(super) type RelationKey = (String, String);

#[derive(Default)]
pub(super) struct Bindings {
    pub(super) names: BTreeMap<String, BTreeSet<RelationKey>>,
}

impl Bindings {
    pub(super) fn collect(
        statements: &[Statement],
        schema: &str,
        state: &SchemaState,
        cte_names: &BTreeSet<String>,
    ) -> Self {
        let mut tables = TableBindings {
            schema,
            state,
            cte_names,
            bindings: Self::default(),
        };
        for statement in statements {
            let _: ControlFlow<()> = statement.visit_erased(&mut tables);
        }
        tables.bindings
    }
}

struct TableBindings<'a> {
    schema: &'a str,
    state: &'a SchemaState,
    cte_names: &'a BTreeSet<String>,
    bindings: Bindings,
}

impl Visitor for TableBindings<'_> {
    type Break = ();

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        let TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } = factor
        else {
            return ControlFlow::Continue(());
        };
        let Some(relation) = relation_key(name, self.schema, self.state, self.cte_names) else {
            return ControlFlow::Continue(());
        };
        let binding = alias
            .as_ref()
            .map(|alias| ident_key(&alias.name))
            .or_else(|| {
                name.0
                    .last()
                    .and_then(|part| part.as_ident())
                    .map(ident_key)
            });
        if let Some(binding) = binding {
            self.bindings
                .names
                .entry(binding)
                .or_default()
                .insert(relation);
        }
        ControlFlow::Continue(())
    }
}

fn relation_key(
    name: &ObjectName,
    schema: &str,
    state: &SchemaState,
    cte_names: &BTreeSet<String>,
) -> Option<RelationKey> {
    let parts = name
        .0
        .iter()
        .filter_map(|part| part.as_ident().map(ident_key))
        .collect::<Vec<_>>();
    let key = match parts.as_slice() {
        [name] if !cte_names.contains(name) => (schema.to_string(), name.clone()),
        [schema, name] => (schema.clone(), name.clone()),
        _ => return None,
    };
    state.relations.contains_key(&key).then_some(key)
}
