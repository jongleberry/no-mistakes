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
        } => opaque_execution(session, *can_end_transaction),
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
        } => {
            if matches!(analysis, FileAnalysis::Projected) {
                record_origin(session, (rel, *source_order), table, *qualified);
            }
        }
        Event::Create {
            definition,
            unqualified_index_table,
            index_owner,
            line,
        } => {
            return create(
                session,
                analysis,
                rel,
                definition,
                index_owner.as_ref(),
                *line,
                unqualified_index_table.is_some(),
            );
        }
        Event::DropTable { table, qualified } => {
            session.drop_table(table, *qualified);
        }
        Event::AlterIndexOwner {
            table,
            effect,
            qualified,
        } => {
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

// Schema replay resolves each creation on its own path, preserving earlier indexes.
fn change_search_path(
    session: &mut Session<'_>,
    analysis: &FileAnalysis,
    default: bool,
    local: bool,
) {
    if matches!(analysis, FileAnalysis::Projected) {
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

fn record_origin<'a>(
    session: &mut Session<'a>,
    origin: (&'a str, usize),
    table: &'a [String; 2],
    qualified: bool,
) {
    // Replay can still place uncertain creations. Only a known temporary
    // relation is outside the permanent schema being compared.
    let relation = session.resolve(table, qualified);
    if relation != Relation::Temporary {
        Rc::make_mut(&mut session.origins).insert(origin, relation == Relation::Permanent);
    }
}

fn opaque_execution(session: &mut Session<'_>, can_end_transaction: bool) {
    session.clear_definitions();
    session.parents = TableParents::unknown();
    session.doubt_origins();
    session.temporaries.forget();
    if can_end_transaction {
        session.invalidate_transactions();
        session.search_path.invalidate();
    } else {
        session.search_path.set(false, false);
    }
}

fn create<'a>(
    session: &mut Session<'a>,
    analysis: &FileAnalysis,
    rel: &'a str,
    definition: &'a SqlMigrationDefinition,
    owner: Option<&'a SqlMigrationIndexOwner>,
    line: usize,
    unqualified: bool,
) -> Option<RuleFinding> {
    if matches!(analysis, FileAnalysis::Projected) {
        if let Some(owner) = owner {
            let origin = (rel, owner.source_order);
            record_origin(session, origin, &owner.table, !unqualified);
        }
        return None;
    }
    if !analysis.permits(session.search_path.known())
        || unqualified
            && owner.is_some_and(|o| session.resolve(&o.table, false) != Relation::Permanent)
    {
        return None;
    }
    let original = session
        .live()
        .entry(definition)
        .or_insert_with(|| LiveDefinition::new(rel, owner));
    (original.file != rel).then(|| super::repeated(rel, line, definition, original.file))
}
