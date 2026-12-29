use super::{
    file_analysis::FileAnalysis,
    index_effects::{self, LiveDefinitions},
    search_path::SearchPath,
    table_parents::TableParents,
    temporaries::Temporaries,
    transactions::Transactions,
};
use crate::redundant_index::{MigrationRunner, RunnerSession, RunnerTransaction};
use no_mistakes_postgres_sql::{
    idents::is_temporary_schema, types::SqlMigrationIndexEffect as Effect,
};
use std::rc::Rc;

/// What an unqualified or qualified relation name refers to in the session.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Relation {
    Permanent,
    Temporary,
    /// The name resolves to a permanent relation unless an opaque statement created a temporary twin.
    MaybeTemporary,
    /// The search path is unknown.
    Unresolved,
}

pub(super) type Origins<'a> = std::collections::BTreeMap<(&'a str, usize), super::Origin>;

/// One migration runner connection replayed in migration order.
#[derive(Default)]
pub(super) struct Session<'a> {
    pub(super) origins: Rc<Origins<'a>>,
    pub(super) live: Rc<LiveDefinitions<'a>>,
    pub(super) parents: TableParents,
    pub(super) search_path: SearchPath,
    pub(super) temporaries: Temporaries,
    pub(super) transactions: Transactions<'a>,
}

impl<'a> Session<'a> {
    pub(super) fn clear_definitions(&mut self) {
        // Only schema replay can prove that a definition reset dropped an index.
        self.live = Rc::default();
    }

    pub(super) fn doubt_origins(&mut self, site: Option<super::Site>) {
        for origin in Rc::make_mut(&mut self.origins).values_mut() {
            if matches!(origin, super::Origin::Proven) {
                *origin = super::Origin::Uncertain(site.clone());
            }
        }
    }

    pub(super) fn live(&mut self) -> &mut LiveDefinitions<'a> {
        Rc::make_mut(&mut self.live)
    }

    pub(super) fn resolve(&self, table: &[String; 2], qualified: bool) -> Relation {
        if qualified {
            return if is_temporary_schema(&table[0]) {
                Relation::Temporary
            } else {
                Relation::Permanent
            };
        }
        if !self.search_path.known() {
            Relation::Unresolved
        } else if self.temporaries.contains(&table[1]) {
            Relation::Temporary
        } else if self.temporaries.unknown() {
            Relation::MaybeTemporary
        } else {
            Relation::Permanent
        }
    }

    pub(super) fn start_file(&mut self, runner: MigrationRunner) {
        if runner.transaction == RunnerTransaction::PerFile {
            self.begin();
        }
    }

    pub(super) fn finish_file(&mut self, runner: MigrationRunner) {
        self.search_path.finish_file();
        if runner.transaction == RunnerTransaction::PerFile && self.in_transaction() {
            self.end(false, false);
        }
        if runner.session == RunnerSession::PerFile {
            if self.in_transaction() {
                self.end(false, true);
            }
            self.search_path = SearchPath::default();
            self.temporaries = Temporaries::default();
            self.transactions = Transactions::default();
        }
    }

    pub(super) fn create_temporary(&mut self, name: &str, on_commit_drop: bool) {
        if !on_commit_drop || self.in_transaction() {
            self.temporaries.create(name, on_commit_drop);
        }
    }

    pub(super) fn inherit(
        &mut self,
        [table, parent]: [&[String; 2]; 2],
        add: bool,
        partition: bool,
        qualified: bool,
    ) {
        match self.resolve(table, qualified) {
            Relation::Permanent => self.parents.update(table, parent, add, partition),
            // On an unknown path the parent may be in any schema, so the child's ancestry
            // is unknown rather than unchanged.
            Relation::Temporary | Relation::MaybeTemporary | Relation::Unresolved => {
                self.parents.mark_unknown(table);
            }
        }
    }

    pub(super) fn drop_table(&mut self, table: &[String; 2], qualified: bool) {
        match self.resolve(table, qualified) {
            Relation::Temporary => self.temporaries.drop(&table[1]),
            Relation::Permanent => {
                index_effects::drop_table_indexes(
                    Rc::make_mut(&mut self.live),
                    table,
                    &self.parents,
                );
                self.parents.drop_table(table);
            }
            Relation::MaybeTemporary => {
                index_effects::drop_table_indexes(
                    Rc::make_mut(&mut self.live),
                    table,
                    &self.parents,
                );
            }
            Relation::Unresolved => {
                self.live()
                    .retain(|definition, _| definition.argument_types.is_some());
                self.parents = TableParents::unknown();
                // The drop may have removed a temporary table of this name.
                if self.temporaries.contains(&table[1]) {
                    self.temporaries.forget();
                }
            }
        }
    }

    pub(super) fn alter_table(
        &mut self,
        table: &'a [String; 2],
        effect: &'a Effect,
        qualified: bool,
        analysis: &FileAnalysis,
    ) {
        if !analysis.permits(true) {
            return;
        }
        let relation = self.resolve(table, qualified);
        match (relation, effect) {
            (Relation::Permanent, _) => {
                let live = Rc::make_mut(&mut self.live);
                index_effects::apply(live, table, effect, &mut self.parents);
            }
            (Relation::Temporary, Effect::RenameTable(new)) => {
                self.temporaries.rename(&table[1], &new[1]);
            }
            (Relation::MaybeTemporary, _) => {
                index_effects::forget_table(Rc::make_mut(&mut self.live), table, &self.parents);
                self.parents.mark_unknown(table);
                if let Effect::RenameTable(new) = effect {
                    self.parents.mark_unknown(new);
                }
            }
            (Relation::Unresolved, Effect::RenameTable(_)) => {
                // The rename may have moved a temporary table off this name.
                if self.temporaries.contains(&table[1]) {
                    self.temporaries.forget();
                }
            }
            (Relation::Temporary | Relation::Unresolved, _) => {}
        }
    }
}
