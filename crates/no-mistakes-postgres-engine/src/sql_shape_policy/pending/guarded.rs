use super::{CatalogTable, ColumnType};
use no_mistakes_postgres_sql::statement_facts::{ColumnAction, PendingChange};

/// An ADD IF NOT EXISTS takes effect only if its name was vacant.
/// Walk back to the earliest matching guard on this column identity.
#[derive(Default)]
pub(super) struct GuardedAdd {
    possible_boolean: Option<bool>,
}

impl GuardedAdd {
    pub(super) fn record(&mut self, change: &PendingChange, definite: bool) {
        self.possible_boolean = Some(!definite || change.boolean != Some(false));
    }

    fn renamed_away(&self, change: &PendingChange, wanted: &str) -> bool {
        self.possible_boolean.is_some()
            && change.column.is_some()
            && change
                .rename
                .as_ref()
                .is_some_and(|rename| rename.source == wanted)
    }

    pub(super) fn relevant(&self, change: &PendingChange, wanted: &str) -> bool {
        if change.action == ColumnAction::CopiedColumns {
            return self.possible_boolean.is_some();
        }
        change.column.as_deref().is_none_or(|name| name == wanted)
            || self.renamed_away(change, wanted)
    }

    pub(super) fn may_survive(&self, change: &PendingChange, definite: bool) -> bool {
        !definite && self.possible_boolean == Some(false) && change.action == ColumnAction::Drop
    }

    pub(super) fn boundary(
        &mut self,
        change: &PendingChange,
        wanted: &str,
        definite: bool,
        unknown_type: bool,
    ) -> Option<ColumnType<'static>> {
        let possible = self.possible_boolean?;
        if change.action == ColumnAction::CopiedColumns {
            return Some(ColumnType::PossibleBoolean);
        }
        if self.renamed_away(change, wanted)
            || change.action == ColumnAction::Drop
            || (change.column.is_none() && change.rename.is_none())
        {
            return Some(added_type(possible || !definite || unknown_type));
        }
        if definite && change.column.is_some() {
            self.possible_boolean = None;
        }
        None
    }

    pub(super) fn catalog(
        &self,
        table: &CatalogTable,
        wanted: &str,
        unknown_type: bool,
    ) -> Option<ColumnType<'static>> {
        let possible = self.possible_boolean?;
        (!table.columns.iter().any(|c| c.name == wanted))
            .then(|| added_type(possible || unknown_type))
    }
}

fn added_type(possible: bool) -> ColumnType<'static> {
    if possible {
        ColumnType::PossibleBoolean
    } else {
        ColumnType::Known(false)
    }
}
