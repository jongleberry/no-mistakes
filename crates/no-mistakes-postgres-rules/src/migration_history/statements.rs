//! What each statement names: to tell which objects an unproven statement leaves alone, and
//! whether a removal may be the rollback of the migration it is in.
use super::{names_table, same_migration, same_name};
use no_mistakes_postgres_sql::sql_names::may_name;
use no_mistakes_postgres_sql::{
    OpaqueSchemaStatement, SchemaProvenance, SqlQualifiedName, SqlSchemaEvent,
    SqlSchemaEventKind as Kind, SqlSchemaFileFacts, SqlSchemaTableMutation as Mutation,
};
use std::collections::{BTreeMap, BTreeSet};

/// Names by file and line. An empty name stands for any object.
type Names = BTreeMap<(String, usize), Vec<String>>;

#[derive(Default)]
pub(super) struct StatementNames {
    dropped_indexes: Names,
    dropped_columns: Names,
    /// Lines with a statement that is no `DROP INDEX`, so that it may create an index.
    beside_drops: BTreeSet<(String, usize)>,
    validated: Names,
    /// How many statements the replay runs on a line.
    steps: BTreeMap<(String, usize), usize>,
    /// The table that an `ALTER` or `DROP TABLE` names.
    changed: Names,
    additions: Vec<Addition>,
}

struct Addition {
    file: String,
    line: usize,
    table: String,
    part: Part,
}

enum Part {
    Table,
    Column(String),
    /// A constraint or an index.
    Named(String),
}

impl StatementNames {
    pub(super) fn collect(files: &[(&str, &SqlSchemaFileFacts)]) -> Self {
        let mut names = Self::default();
        for (file, facts) in files {
            for drop in &facts.dropped_indexes {
                let name = drop.name.rsplit('.').next().unwrap_or_default();
                add(&mut names.dropped_indexes, file, drop.line, name);
            }
            for event in &facts.schema_events {
                names.collect_event(file, event);
            }
            for validate in &facts.validated_constraints {
                add(&mut names.validated, file, validate.line, &validate.name);
            }
            let unread = || facts.unanalyzable_statements.iter().map(|it| it.line);
            for line in facts.schema_events.iter().map(|it| it.line).chain(unread()) {
                let at = ((*file).to_owned(), line.max(1));
                *names.steps.entry(at).or_default() += 1;
            }
            let others = facts.schema_events.iter().filter(|event| {
                !matches!(
                    event.kind,
                    Kind::DropIndex { .. } | Kind::ConditionalDropIndex { .. }
                )
            });
            let lines = others.map(|event| event.line).chain(unread());
            names
                .beside_drops
                .extend(lines.map(|line| ((*file).to_owned(), line.max(1))));
        }
        names
    }

    fn collect_event(&mut self, file: &str, event: &SqlSchemaEvent) {
        let changed = match &event.kind {
            Kind::DropTable { table, .. } => &table.name,
            _ => event.altered_relation().unwrap_or_default(),
        };
        add(&mut self.changed, file, event.line, changed);
        let named = |name: &Option<String>| name.clone().map(Part::Named);
        let (table, part) = match &event.kind {
            Kind::CreateTable(create) => (&create.table, Some(Part::Table)),
            Kind::AddColumn { table, column, .. } => {
                (table, Some(Part::Column(column.name.clone())))
            }
            Kind::AddConstraint {
                table, constraint, ..
            } => (table, named(&constraint.name().map(str::to_owned))),
            Kind::CreateIndex(index) => {
                let name = index.name.as_ref().map(|name| name.name.clone());
                (&index.table, named(&name))
            }
            Kind::AlterTable {
                table, mutation, ..
            } => match mutation {
                Mutation::AddConstraintUsingIndex { name, index, .. } => {
                    (table, named(&name.clone().or_else(|| Some(index.clone()))))
                }
                Mutation::DropColumns { columns, .. } => {
                    for column in columns {
                        add(&mut self.dropped_columns, file, event.line, column);
                    }
                    return;
                }
                _ => return,
            },
            _ => return,
        };
        self.additions.extend(part.map(|part| Addition {
            file: file.to_owned(),
            line: event.line.max(1),
            table: written(table),
            part,
        }));
    }

    /// Whether the migration that removes something at `at` adds it, its table or its column.
    /// The removal may then be its rollback, which a deployed database never runs. Within one
    /// file the add must come first. Any other file of the migration counts, whatever the order.
    pub(super) fn added_before(
        &self,
        at: &SchemaProvenance,
        (schema, table): (&str, &str),
        name: &str,
    ) -> bool {
        let columns = self.dropped_columns.get(&(at.file.clone(), at.line));
        self.additions.iter().any(|added| {
            same_migration(&added.file, &at.file)
                && (added.file != at.file || added.line < at.line)
                && names_table(&added.table, schema, table)
                && match &added.part {
                    Part::Table => true,
                    Part::Column(column) => columns.is_some_and(|gone| gone.contains(column)),
                    Part::Named(added) => same_name(added, name),
                }
        })
    }

    /// Two statements that create one table may belong to two databases.
    pub(super) fn created_twice(&self, (schema, name): (&str, &str)) -> bool {
        let creates = |added: &&Addition| {
            matches!(added.part, Part::Table) && names_table(&added.table, schema, name)
        };
        self.additions.iter().filter(creates).nth(1).is_some()
    }

    pub(super) fn drop_other_index(&self, statement: &OpaqueSchemaStatement, index: &str) -> bool {
        only_others(&self.dropped_indexes, statement, |it| may_name(it, index))
    }

    /// Whether a statement does nothing but validate constraints of other names.
    pub(super) fn validate_others(&self, statement: &OpaqueSchemaStatement, name: &str) -> bool {
        let at = (statement.file.clone(), statement.line);
        let validates = self.validated.get(&at).map(Vec::len);
        validates == self.steps.get(&at).copied()
            && only_others(&self.validated, statement, |it| same_name(it, name))
    }

    pub(super) fn only_drop_indexes(&self, statement: &OpaqueSchemaStatement) -> bool {
        let at = (statement.file.clone(), statement.line);
        self.dropped_indexes.contains_key(&at) && !self.beside_drops.contains(&at)
    }

    /// Replay doubts every table when it does not know the one that a statement names.
    pub(super) fn change_other(&self, statement: &OpaqueSchemaStatement, table: &str) -> bool {
        statement.target.is_none()
            && only_others(&self.changed, statement, |it| same_name(it, table))
    }
}

fn written(table: &SqlQualifiedName) -> String {
    match &table.schema {
        Some(schema) => format!("{schema}.{}", table.name),
        None => table.name.clone(),
    }
}

fn add(names: &mut Names, file: &str, line: usize, name: &str) {
    names
        .entry((file.to_owned(), line.max(1)))
        .or_default()
        .push(name.to_owned());
}

fn only_others(
    names: &Names,
    statement: &OpaqueSchemaStatement,
    is_wanted: impl Fn(&str) -> bool,
) -> bool {
    names
        .get(&(statement.file.clone(), statement.line))
        .is_some_and(|names| {
            let may_be = |name: &String| name.is_empty() || is_wanted(name);
            !names.iter().any(may_be)
        })
}
