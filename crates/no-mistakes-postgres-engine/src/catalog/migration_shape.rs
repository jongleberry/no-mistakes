use super::from_state::{format_relation_key, function_key};
use super::{CatalogObjectRef, SchemaCatalog};
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, CategoryCoverage, SchemaCoverageCategory as Category, SchemaProvenance,
    SchemaRelationKind, SchemaState,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
mod column_types;
mod coverage;
mod members;
mod primary_keys;
pub(super) use column_types::{ColumnTypeGap, UnknownColumnTypes};

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default)]
pub(super) struct MigrationLocations {
    objects: BTreeMap<String, SchemaProvenance>,
    unknown: BTreeMap<String, BTreeSet<Category>>,
    incomplete: BTreeSet<Category>,
    unknown_types: UnknownColumnTypes,
    domain_types: BTreeMap<String, BTreeMap<String, String>>,
    complete_before_type_gaps: bool,
    pub(super) unobserved_view_moves: bool,
    known_primary_keys: BTreeSet<String>,
    pub(super) first: Option<SchemaProvenance>,
    pub(super) system_inventory_gaps: BTreeSet<String>,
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
        supplemental_tables: &BTreeMap<String, (SchemaProvenance, bool)>,
        supplemental_enums: &BTreeMap<String, SchemaProvenance>,
        supplemental_views: impl Iterator<Item = (CatalogObjectRef, SchemaProvenance)>,
    ) -> Self {
        let schema = self.schema.as_deref();
        let mut locations = MigrationLocations {
            first: state
                .migration_order
                .first()
                .map(|path| SchemaProvenance::new(path, 1)),
            incomplete,
            ..Default::default()
        };
        for (key, relation) in &state.relations {
            if relation.temporary || schema.is_some_and(|scope| scope != key.0) {
                continue;
            }
            let table = format_relation_key(&key.0, &key.1, schema);
            locations.add_primary_key(&table, &relation.coverage);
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
                    if let Some(domain_type) = &column.domain_type {
                        locations
                            .domain_types
                            .entry(table.clone())
                            .or_default()
                            .insert(column.name.clone(), domain_type.clone());
                    }
                }
            }
            for category in Category::ALL {
                let CategoryCoverage::Unknown { file, line, .. } =
                    relation.coverage.category(category)
                else {
                    continue;
                };
                if !resolved.get(key).is_some_and(|set| set.contains(&category)) {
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
        for (name, (origin, columns_known)) in supplemental_tables {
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
        for (name, origin) in supplemental_enums {
            locations.add(CatalogObjectRef::Enum(name.clone()), origin);
        }
        for (view, origin) in supplemental_views {
            locations.add(view, &origin);
        }
        self.locations.shape = locations;
        self
    }

    #[doc(hidden)]
    pub fn has_unobserved_view_moves(&self) -> bool {
        self.locations.shape.unobserved_view_moves
    }

    pub fn migration_anchor(&self) -> Option<&SchemaProvenance> {
        self.locations.shape.first.as_ref()
    }

    pub fn migration_object_location(&self, object: &str) -> Option<&SchemaProvenance> {
        self.locations.shape.objects.get(object)
    }

    pub fn locate_shape_findings(
        &self,
        findings: &mut Vec<RuleFinding>,
        path: &str,
        matches: impl Fn(&str) -> bool,
    ) {
        findings.retain_mut(|finding| {
            if finding.file != path {
                return true;
            }
            let Some(origin) = finding
                .target
                .as_deref()
                .and_then(|object| self.migration_object_location(object))
            else {
                return true;
            };
            if !matches(&origin.file) {
                return false;
            }
            if let Some(message) = finding.message.strip_prefix(path) {
                finding.message = format!("{}{message}", origin.file);
            }
            finding.file.clone_from(&origin.file);
            finding.line = origin.line;
            true
        });
    }
}
