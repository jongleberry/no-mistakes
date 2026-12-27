use super::{
    file_analysis::FileAnalysis,
    index_effects::{self, LiveDefinition},
    session::{Relation, Session},
    table_parents::TableParents,
    temporaries::Temporaries,
};
use no_mistakes_postgres_sql::types::{
    SqlMigrationDefinition, SqlMigrationDefinitionEvent as Event, SqlMigrationIndexOwner,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::rc::Rc;

/// Replay one definition event; returns a repeated-definition finding when one applies.
pub(super) fn apply<'a>(
    session: &mut Session<'a>,
    analysis: &FileAnalysis,
    rel: &'a str,
    event: &'a Event,
) -> Option<RuleFinding> {
    match event {
        Event::SearchPath { default, local, .. } => {
            change_search_path(session, analysis, *default, *local);
        }
        Event::TransactionStart => session.begin(),
        Event::TransactionEnd { chain, rolled_back } => session.end(*chain, *rolled_back),
        Event::Savepoint(name) => session.savepoint(name),
        Event::RollbackToSavepoint(name) => session.rollback_to(name),
        Event::ReleaseSavepoint(name) => session.release(name),
        Event::DiscardTemporary { all } => {
            session.temporaries = Temporaries::default();
            if *all {
                session.discard_all();
            }
        }
        Event::Reset => {
            session.clear_definitions();
            session.parents = TableParents::unknown();
            session.temporaries.drop_unknown();
            session.search_path.barrier();
        }
        Event::OpaqueExecution {
            can_end_transaction,
        } => {
            session.clear_definitions();
            session.parents = TableParents::unknown();
            session.doubt_origins();
            session.temporaries.forget();
            if *can_end_transaction {
                session.invalidate_transactions();
                session.search_path.invalidate();
            } else {
                session.search_path.set(false, false);
            }
        }
        Event::ResetDefinitions => session.clear_definitions(),
        Event::TemporaryTable {
            name,
            on_commit_drop,
        } => session.create_temporary(name, *on_commit_drop),
        Event::TableCreated { table, qualified } => {
            if analysis.permits_relation(*qualified, &session.search_path) {
                session.parents.created(table);
            }
        }
        Event::TableInheritance {
            table,
            parent,
            add,
            partition,
            qualified,
        } => {
            if analysis.permits(true) {
                session.inherit([table, parent], *add, *partition, *qualified);
            }
        }
        Event::ConstraintIndex {
            table,
            qualified,
            source_order,
        } => create_constraint_index(session, analysis, (rel, *source_order), table, *qualified),
        Event::DropTable { table, qualified } => {
            session.drop_table(table, *qualified);
        }
        Event::AlterIndexOwner {
            table,
            effect,
            qualified,
        } => {
            // Schema replay verifies the surviving constraint and its keys.
            // An unrelated column or constraint change leaves it intact.
            session.alter_table(table, effect, *qualified, analysis);
        }
        _ if !analysis.permits(session.search_path.known()) => {}
        Event::ResetFunctions => {
            session
                .live()
                .retain(|definition, _| definition.argument_types.is_none());
        }
        Event::ResetIndexes => {
            session
                .live()
                .retain(|definition, _| definition.argument_types.is_some());
        }
        Event::Create {
            definition,
            unqualified_index_table,
            index_owner,
            line,
        } => {
            let owner = index_owner.as_ref();
            return create(
                session,
                rel,
                definition,
                owner,
                *line,
                unqualified_index_table,
            );
        }
        Event::Drop(definition) => {
            session.live().remove(definition);
        }
        Event::DropIndex(name) => {
            index_effects::drop_index(Rc::make_mut(&mut session.live), name, &session.parents);
        }
        Event::DropFunction(name) => {
            session
                .live()
                .retain(|key, _| key.argument_types.is_none() || key.name != *name);
        }
    }
    None
}

fn change_search_path(
    session: &mut Session<'_>,
    analysis: &FileAnalysis,
    default: bool,
    local: bool,
) {
    // Equal-key checks resolve each creation against schema replay.
    // Changing the namespace does not drop an existing index.
    if matches!(analysis, FileAnalysis::Projected) {
        // Resume tracking after an opaque statement in an earlier file.
        session.search_path.set(true, false);
        return;
    }
    session.clear_definitions();
    if analysis.permits(true) {
        session.search_path.set(default, local);
    } else {
        session.search_path.invalidate();
    }
}

fn create_constraint_index<'a>(
    session: &mut Session<'a>,
    analysis: &FileAnalysis,
    origin: (&'a str, usize),
    table: &'a [String; 2],
    qualified: bool,
) {
    if analysis.permits_relation(qualified, &session.search_path)
        && session.resolve(table, qualified) == Relation::Permanent
    {
        Rc::make_mut(&mut session.origins).insert(origin, true);
    }
}

fn create<'a>(
    session: &mut Session<'a>,
    rel: &'a str,
    definition: &'a SqlMigrationDefinition,
    index_owner: Option<&'a SqlMigrationIndexOwner>,
    line: usize,
    unqualified_index_table: &Option<String>,
) -> Option<RuleFinding> {
    if let Some(table) = unqualified_index_table {
        let table = [definition.name[0].clone(), table.clone()];
        if session.resolve(&table, false) != Relation::Permanent {
            return None;
        }
    }
    // The same name can be live in multiple schemas. Track each statement
    // through transaction boundaries and let schema replay resolve drops.
    if let Some(owner) = index_owner {
        Rc::make_mut(&mut session.origins).insert((rel, owner.source_order), true);
    }
    let original = session
        .live()
        .entry(definition)
        .or_insert_with(|| LiveDefinition::new(rel, index_owner));
    (original.file != rel).then(|| super::repeated(rel, line, definition, original.file))
}
