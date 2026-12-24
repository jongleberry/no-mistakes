use super::from_state::{format_relation_key, function_key};
use super::{CatalogObjectRef, SchemaCatalog};
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, CategoryCoverage, SchemaCoverageCategory as Category, SchemaProvenance,
    SchemaRelationKind, SchemaState,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
mod column_types;
mod coverage;
mod findings;
mod members;
mod ordering;
mod primary_keys;
pub(super) use column_types::{ColumnTypeGap, UnknownColumnTypes};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default)]
pub(super) struct MigrationLocations {
    objects: BTreeMap<String, SchemaProvenance>,
    possible_check_drops: BTreeSet<String>,
    unknown: BTreeMap<String, BTreeSet<Category>>,
    incomplete: BTreeSet<Category>,
    unknown_types: UnknownColumnTypes,
    column_types: BTreeMap<String, BTreeMap<String, column_types::ReplayType>>,
    complete_before_type_gaps: bool,
    pub(super) unobserved_view_moves: bool,
    pub(super) covered_key_columns: BTreeMap<String, BTreeMap<String, BTreeSet<String>>>,
    pub(super) covered_primary_columns: BTreeMap<String, BTreeSet<String>>,
    known_primary_keys: BTreeSet<String>,
    known_non_primary_constraints: BTreeSet<String>,
    pub(super) first: Option<SchemaProvenance>,
    pub(super) system_inventory_gaps: BTreeSet<String>,
    uncertain_relation_comments: BTreeSet<String>,
    uncertain_comments: BTreeMap<String, BTreeSet<String>>,
    ordering_columns: BTreeMap<String, BTreeSet<String>>,
    /// Tables the ordering snapshot carries rows for; `Some` only when the
    /// projection ran with ordering evidence. Strict resolution treats a
    /// target outside this set as uncovered no matter what replay proved.
    pub(super) ordering_tables: Option<BTreeSet<String>>,
    /// Categories the ordering overlay resolved per replay target: exactly
    /// the evidence the projection merged, so strict resolution never clears
    /// a gap the rule scan cannot see.
    pub(super) ordering_resolved: BTreeMap<(String, String), BTreeSet<Category>>,
}

/// Objects a catalog supplement supplies beyond what replay saw.
pub(super) struct Supplemental<'a, V> {
    pub(super) tables: &'a BTreeMap<String, (SchemaProvenance, bool)>,
    pub(super) enums: &'a BTreeMap<String, SchemaProvenance>,
    pub(super) views: V,
}

/// Ordering-coverage overlay provenance threaded into the migration
/// projection: per-table columns sourced from ordering rows, plus the set of
/// tables the snapshot carries at all (`Some` only for ordering projections).
pub(super) struct OrderingOverlay<'a> {
    pub(super) columns: &'a BTreeMap<String, BTreeSet<String>>,
    pub(super) tables: Option<&'a BTreeSet<String>>,
}

impl SchemaCatalog {
    /// Views whose reads cannot be ruled out when checking for write-only columns.
    pub fn view_definition_gaps(&self) -> impl Iterator<Item = CatalogObjectRef> + '_ {
        self.views()
            .filter(|view| view.definition.is_empty())
            .map(|view| {
                if view.materialized {
                    CatalogObjectRef::MaterializedView(view.name.clone())
                } else {
                    CatalogObjectRef::View(view.name.clone())
                }
            })
            .chain(self.uncertain_view_presence.iter().cloned())
    }

    pub fn view_gap_needs_system_inventory(&self, view: &CatalogObjectRef) -> bool {
        match view {
            CatalogObjectRef::View(name) | CatalogObjectRef::MaterializedView(name) => {
                self.locations.shape.system_inventory_gaps.contains(name)
            }
            _ => false,
        }
    }

    pub(super) fn with_migration_locations(
        mut self,
        state: &SchemaState,
        resolved: &BTreeMap<(String, String), BTreeSet<Category>>,
        incomplete: BTreeSet<Category>,
        supplemental: Supplemental<'_, impl Iterator<Item = (CatalogObjectRef, SchemaProvenance)>>,
        ordering: OrderingOverlay<'_>,
    ) -> Self {
        let schema = self.schema.as_deref();
        let mut locations = MigrationLocations {
            first: state
                .migration_order
                .first()
                .map(|path| SchemaProvenance::new(path, 1)),
            incomplete,
            ordering_columns: ordering.columns.clone(),
            ordering_tables: ordering.tables.cloned(),
            ordering_resolved: if ordering.tables.is_some() {
                resolved.clone()
            } else {
                BTreeMap::new()
            },
            ..Default::default()
        };
        for (key, relation) in &state.relations {
            if relation.temporary || schema.is_some_and(|scope| scope != key.0) {
                continue;
            }
            let table = format_relation_key(&key.0, &key.1, schema);
            locations.add_constraint_coverage(&table, &relation.coverage);
            let object = match relation.kind {
                SchemaRelationKind::Table | SchemaRelationKind::PartitionedTable => {
                    CatalogObjectRef::Table(table.clone())
                }
                SchemaRelationKind::ForeignTable => continue,
                SchemaRelationKind::View => CatalogObjectRef::View(table.clone()),
                SchemaRelationKind::MaterializedView => {
                    CatalogObjectRef::MaterializedView(table.clone())
                }
            };
            locations.add(object, &relation.provenance);
            locations.add_members(state, key, &table);
            if relation.coverage.columns.is_proven() {
                for column in &relation.columns {
                    locations.record_type(state, &table, column);
                }
            }
            for category in Category::ALL {
                let CategoryCoverage::Unknown { file, line, .. } =
                    relation.coverage.category(category)
                else {
                    continue;
                };
                if !resolved.get(key).is_some_and(|set| set.contains(&category)) {
                    if category == Category::ColumnComments {
                        locations.record_uncertain_comments(&table, relation);
                    }
                    locations
                        .unknown
                        .entry(table.clone())
                        .or_default()
                        .insert(category);
                    continue;
                }
                if let Some(projected) = self.relation(&table) {
                    locations.add_supplement_members(
                        projected,
                        category,
                        &SchemaProvenance::new(file, *line),
                    );
                }
            }
        }
        for (key, function) in &state.functions {
            if schema.is_none_or(|scope| scope == key.schema) {
                locations.add(
                    CatalogObjectRef::Function(function_key(key, function, schema)),
                    &function.provenance,
                );
            }
        }
        for ((owner, name), entry) in &state.enums {
            let key = format_relation_key(owner, name, schema.filter(|scope| *scope == owner));
            locations.add(CatalogObjectRef::Enum(key), &entry.provenance);
        }
        for (name, (origin, columns_known)) in supplemental.tables {
            if let Some(table) = self.relation(name) {
                if !columns_known {
                    locations
                        .unknown
                        .entry(name.clone())
                        .or_default()
                        .insert(Category::Columns);
                }
                locations.add(CatalogObjectRef::Table(name.clone()), origin);
                for category in Category::ALL {
                    locations.add_supplement_members(table, category, origin);
                }
            }
        }
        for (name, origin) in supplemental.enums {
            locations.add(CatalogObjectRef::Enum(name.clone()), origin);
        }
        for (view, origin) in supplemental.views {
            locations.add(view, &origin);
        }
        self.locations.shape = locations;
        self
    }

    #[doc(hidden)]
    pub fn has_unobserved_view_moves(&self) -> bool {
        self.locations.shape.unobserved_view_moves
    }
}
