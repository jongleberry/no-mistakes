use no_mistakes_postgres_sql::{erased_visit::VisitErased, idents::ident_key, SchemaState};
use sqlparser::ast::{ObjectName, Select, Statement, TableFactor, Visitor};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

pub(super) type RelationKey = (String, String);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct RelationBinding {
    pub(super) relation: RelationKey,
    column_aliases: BTreeMap<String, String>,
    hidden_columns: BTreeSet<String>,
}

impl RelationBinding {
    pub(super) fn original_column<'a>(&'a self, column: &'a str) -> Option<&'a str> {
        if let Some(original) = self.column_aliases.get(column) {
            return Some(original);
        }
        (!self.hidden_columns.contains(column)).then_some(column)
    }
}

#[derive(Default)]
pub(super) struct SelectBindings {
    pub(super) names: BTreeMap<String, BTreeSet<RelationBinding>>,
    pub(super) using: BTreeSet<super::using::UsingKey>,
    pub(super) single_source: bool,
}

pub(super) struct ScopedBindings {
    pub(super) selects: BTreeMap<usize, SelectBindings>,
}

impl ScopedBindings {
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
            next_select: 0,
            select_stack: Vec::new(),
            scoped: Self {
                selects: BTreeMap::new(),
            },
        };
        for statement in statements {
            let _: ControlFlow<()> = statement.visit_erased(&mut tables);
        }
        tables.scoped
    }

    pub(super) fn select(&self, select: usize) -> Option<&SelectBindings> {
        self.selects.get(&select)
    }
}

struct TableBindings<'a> {
    schema: &'a str,
    state: &'a SchemaState,
    cte_names: &'a BTreeSet<String>,
    next_select: usize,
    select_stack: Vec<usize>,
    scoped: ScopedBindings,
}

impl Visitor for TableBindings<'_> {
    type Break = ();

    fn pre_visit_select(&mut self, select_ast: &Select) -> ControlFlow<()> {
        let select = self.next_select;
        self.next_select += 1;
        self.select_stack.push(select);
        let bindings = self.scoped.selects.entry(select).or_default();
        bindings.using = super::using::using_constraints(select_ast);
        bindings.single_source = matches!(
            select_ast.from.as_slice(),
            [source] if source.joins.is_empty()
                && matches!(source.relation, TableFactor::Table { args: None, .. })
        );
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, _select: &Select) -> ControlFlow<()> {
        self.select_stack.pop();
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        let Some(select) = self.select_stack.last().copied() else {
            return ControlFlow::Continue(());
        };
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
        let binding_name = alias
            .as_ref()
            .map(|alias| ident_key(&alias.name))
            .or_else(|| {
                name.0
                    .last()
                    .and_then(|part| part.as_ident())
                    .map(ident_key)
            });
        if let Some(binding_name) = binding_name {
            let binding = relation_binding(&relation, alias.as_ref(), self.state);
            self.scoped
                .selects
                .entry(select)
                .or_default()
                .names
                .entry(binding_name)
                .or_default()
                .insert(binding);
        }
        ControlFlow::Continue(())
    }
}

pub(super) fn relation_binding(
    relation: &RelationKey,
    alias: Option<&sqlparser::ast::TableAlias>,
    state: &SchemaState,
) -> RelationBinding {
    let mut column_aliases = BTreeMap::new();
    let mut hidden_columns = BTreeSet::new();
    if let Some(alias) = alias {
        for (exposed, original) in alias
            .columns
            .iter()
            .zip(state.relations[relation].columns.iter())
        {
            hidden_columns.insert(original.name.clone());
            column_aliases.insert(ident_key(&exposed.name), original.name.clone());
        }
    }
    RelationBinding {
        relation: relation.clone(),
        column_aliases,
        hidden_columns,
    }
}

pub(super) fn relation_key(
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
