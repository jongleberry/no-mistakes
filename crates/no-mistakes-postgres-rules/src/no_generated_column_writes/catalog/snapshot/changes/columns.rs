use super::{relation_suffix_key, MigrationChanges, SqlSchemaFileFacts};
use no_mistakes_postgres_sql::schema_state::{
    SqlSchemaEvent, SqlSchemaEventKind, SqlSchemaTableMutation,
};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type Renames<'a> = VecDeque<(usize, &'a SqlSchemaFileFacts, &'a SqlSchemaEvent)>;

pub(super) fn collect<'a>(files: &[&'a SqlSchemaFileFacts]) -> Renames<'a> {
    let mut result = VecDeque::new();
    let mut offset = 0;
    for &file in files {
        for event in &file.schema_events {
            if matches!(
                event.kind,
                SqlSchemaEventKind::AlterTable {
                    mutation: SqlSchemaTableMutation::RenameColumn { .. }
                        | SqlSchemaTableMutation::RenameTable { .. },
                    ..
                } | SqlSchemaEventKind::CreateSchema { .. }
                    | SqlSchemaEventKind::DiscardSession
                    | SqlSchemaEventKind::DiscardTemp { conditional: false }
            ) {
                let before = file.table_events.partition_point(|item| {
                    (item.source_order(), item.execution_position())
                        < (event.source_order.as_slice(), event.execution_position())
                });
                result.push_back((offset + before, file, event));
            }
        }
        offset += file.table_events.len();
    }
    result
}

impl<'a> MigrationChanges<'a> {
    pub(super) fn renames(
        &mut self,
        events: &mut Renames<'a>,
        ordinal: usize,
        namespace: Option<&str>,
        visible: &BTreeSet<String>,
        temporary: &mut BTreeMap<String, bool>,
    ) {
        while let Some((at, file, event)) = events.pop_front_if(|item| item.0 <= ordinal) {
            if let SqlSchemaEventKind::CreateSchema { name, conditional } = &event.kind {
                let schema = no_mistakes_postgres_sql::idents::relation_part_key(name);
                for placement in self.placements.values_mut().flatten() {
                    if *conditional {
                        if placement.path.contains(&schema) {
                            placement.later_schemas.insert(schema.clone());
                        }
                    } else {
                        placement.path.retain(|candidate| candidate != &schema);
                        placement.possible_survivors.remove(&schema);
                    }
                }
                continue;
            }
            let SqlSchemaEventKind::AlterTable {
                table, mutation, ..
            } = &event.kind
            else {
                // The only other collected events are definite session or temp discards.
                temporary.clear();
                continue;
            };
            let name = super::super::super::live::views::view_identity(table, None, None);
            let scope = event
                .search_path
                .as_ref()
                .or_else(|| file.search_path_before(event.execution_position()));
            let implicit_temp = table.schema.is_none()
                && !matches!(scope, Some(SqlCreationNamespace::Ordered(_)))
                && temporary.contains_key(name.as_str());
            let key = SqlCreationNamespace::mutation_key(scope, &name, namespace, |key| {
                key.strip_prefix("pg_temp.").map_or_else(
                    || visible.contains(key),
                    |bare| temporary.contains_key(bare),
                )
            });
            if implicit_temp || key.as_deref().is_some_and(|k| k.starts_with("pg_temp.")) {
                if let SqlSchemaTableMutation::RenameTable { new } = mutation {
                    let earlier = table.schema.is_none()
                        && (visible.contains(&name) || self.placements.contains_key(&name))
                        && super::super::super::live::rename::earlier_permanent(scope, |schema| {
                            self.placements.get(&name).is_none_or(|paths| {
                                paths.iter().any(|p| {
                                    p.path.iter().any(|s| s == schema)
                                        || (p.possible_survivors.contains(schema)
                                            && visible.contains(&format!(
                                                "{schema}.{}",
                                                no_mistakes_postgres_sql::idents::relation_part_key(
                                                    new
                                                )
                                            )))
                                })
                            })
                        });
                    if table.schema.is_none() && self.placements.contains_key(&name) {
                        self.temp_renames
                            .insert((&file.path, &event.source_order), !earlier);
                    }
                    if earlier {
                        continue;
                    }
                    if let Some(drop) = temporary.remove(relation_suffix_key(&name)) {
                        temporary.insert(
                            no_mistakes_postgres_sql::idents::relation_part_key(new),
                            drop,
                        );
                    }
                }
                continue;
            }
            let (Some(key), SqlSchemaTableMutation::RenameColumn { old, new }) = (key, mutation)
            else {
                continue;
            };
            if visible.contains(key.as_ref()) {
                self.exact
                    .entry(key.into_owned())
                    .or_default()
                    .renames
                    .push((at, old, new));
            }
        }
    }
}

impl MigrationChanges<'_> {
    pub(super) fn was_dropped(&self, key: &str, namespace: Option<&str>) -> bool {
        let dropped = |key| self.exact.get(key).is_some_and(|table| table.table_dropped);
        dropped(key)
            || namespace.is_some_and(|ns| {
                let bare = relation_suffix_key(key);
                bare != key && key == format!("{ns}.{bare}") && dropped(bare)
            })
    }
}
