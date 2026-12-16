use super::{relation_part_key, CatalogTable, ColumnType, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::{ColumnAction, PendingChange};

/// An ADD IF NOT EXISTS takes effect only if its name was vacant.
/// Walk back to the earliest matching guard on this column identity.
#[derive(Default)]
pub(super) struct GuardedAdd {
    possible_boolean: Option<bool>,
    dropped_parent: Option<String>,
    followed: bool,
    replacement: bool,
    replayed: bool,
    renamed: bool,
}

impl GuardedAdd {
    pub(super) fn active(&self) -> bool {
        self.possible_boolean.is_some()
    }

    pub(super) fn new(replayed: bool) -> Self {
        Self {
            replayed,
            ..Self::default()
        }
    }

    pub(super) fn relation<'a>(
        &self,
        catalog: &'a SchemaCatalog,
        table: &'a CatalogTable,
        name: &str,
    ) -> &'a CatalogTable {
        if self.followed {
            return catalog.bounded_relation(name).unwrap_or(table);
        }
        table
    }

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
        if matches!(
            change.action,
            ColumnAction::CopiedColumns | ColumnAction::Like(_) | ColumnAction::Inherited(_)
        ) {
            return change.guarded_create_start.is_some() || self.replacement || self.active();
        }
        change.action != ColumnAction::View
            && change.column.as_deref().is_none_or(|name| name == wanted)
            || self.renamed_away(change, wanted)
    }

    pub(super) fn follow(&mut self, replacement: bool) {
        self.replacement |= replacement;
        self.followed = true;
    }

    pub(super) fn may_survive(
        &mut self,
        change: &PendingChange,
        definite: bool,
        name: &str,
    ) -> bool {
        if definite || self.possible_boolean != Some(false) || change.action != ColumnAction::Drop {
            return false;
        }
        // Remember a sole parent only for a local CREATE. A local column
        // declaration will be visited before its inheritance marker.
        if let Some(links) = change.recursive.as_ref().and_then(|links| links.get(name)) {
            if links.local && links.edges.len() == 1 {
                if let Some(schema) = &change.schema {
                    let key = format!(
                        "{}.{}",
                        relation_part_key(schema),
                        relation_part_key(&change.table)
                    );
                    if links.edges[0].parent == key && links.edges[0].attached {
                        self.dropped_parent = Some(key);
                    }
                }
            }
        }
        true
    }

    pub(super) fn copy_source<'a>(
        &mut self,
        change: &'a PendingChange,
        definite: bool,
        history: &super::creation::History<'_>,
    ) -> Option<std::borrow::Cow<'a, str>> {
        let source = match &change.action {
            ColumnAction::Like(source) => source,
            ColumnAction::Inherited(source) if self.dropped_parent.as_ref() != Some(source) => {
                source
            }
            _ => return None,
        };
        if !definite {
            return None;
        }
        let source = history.copy_name(change, source)?;
        self.follow(false);
        Some(source)
    }

    pub(super) fn boundary(
        &mut self,
        change: &PendingChange,
        wanted: &str,
        definite: bool,
        unknown_type: bool,
    ) -> Option<ColumnType<'static>> {
        // A replacement cannot cross a DROP to reuse an earlier table's type.
        let possible = self.possible_boolean.or(self.replacement.then_some(true))?;
        if matches!(
            change.action,
            ColumnAction::Inherited(_) | ColumnAction::Like(_) | ColumnAction::CopiedColumns
        ) {
            if matches!(&change.action, ColumnAction::Inherited(parent) if self.dropped_parent.as_ref() == Some(parent))
            {
                return Some(added_type(possible || unknown_type));
            }
            return Some(ColumnType::PossibleBoolean);
        }
        if self.renamed_away(change, wanted)
            || change.action == ColumnAction::Drop
            || (change.column.is_none() && change.rename.is_none())
        {
            return Some(added_type(possible || !definite || unknown_type));
        }
        if definite && change.column.is_some() {
            if change.rename.is_some() {
                // The rename proves existence. Retain the lookup only to
                // trace earlier declarations, including a copied source.
                self.renamed = true;
            } else {
                self.possible_boolean = None;
            }
        }
        None
    }

    pub(super) fn catalog(
        &self,
        catalog: &SchemaCatalog,
        table: &CatalogTable,
        name: &str,
        wanted: &str,
        unknown_type: bool,
    ) -> Option<ColumnType<'static>> {
        let possible = self.possible_boolean.or(self.replacement.then_some(true))?;
        // A final catalog cannot settle a guarded read across a rollback
        // or a later type change. This also applies to a renamed column
        // whose declaration predates the current migration.
        if self.replayed {
            return Some(ColumnType::PossibleBoolean);
        }
        if self.followed {
            let Some(origin) = catalog.bounded_relation(name) else {
                return Some(ColumnType::PossibleBoolean);
            };
            return Some(match origin.columns.iter().find(|c| c.name == wanted) {
                Some(c) if c.type_uncertainty.is_none() && !unknown_type => {
                    ColumnType::Known(c.data_type == "boolean")
                }
                Some(_) => ColumnType::PossibleBoolean,
                None if catalog.observed_columns(&origin.name) => {
                    added_type(possible || unknown_type)
                }
                None => ColumnType::PossibleBoolean,
            });
        }
        if self.renamed {
            return None;
        }
        (!table.columns.iter().any(|c| c.name == wanted))
            .then(|| added_type(possible || unknown_type || !catalog.observed_columns(&table.name)))
    }
}

fn added_type(possible: bool) -> ColumnType<'static> {
    if possible {
        ColumnType::PossibleBoolean
    } else {
        ColumnType::Known(false)
    }
}
