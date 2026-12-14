use super::super::{possible_tables, resolve};
use super::Kind;
use crate::idents::stored_identifier;
use crate::schema_state::{SchemaProvenance, SchemaState};
use std::collections::BTreeSet;

// A surviving name still identifies the old column unless another operation
// could have reused it. Track that possibility separately from comment writes.
pub(in crate::schema_state::replay) fn invalidate_displaced_comments(
    state: &mut SchemaState,
    kind: &Kind,
    unknown_path: bool,
    provenance: &SchemaProvenance,
) {
    let (table, only, removed, introduced) = match kind {
        Kind::OpaqueAlter {
            table,
            only,
            displaced_columns,
            introduced_column,
            ..
        } if !displaced_columns.is_empty() || introduced_column.is_some() => (
            table,
            only,
            displaced_columns.as_slice(),
            introduced_column.as_deref(),
        ),
        Kind::AddColumn {
            table,
            only,
            column,
            ..
        } => (table, only, &[][..], Some(column.name.as_str())),
        Kind::AlterTable {
            table,
            only,
            mutation: crate::schema_state::SqlSchemaTableMutation::RenameColumn { new, .. },
            ..
        } => (table, only, &[][..], Some(new.as_str())),
        _ => return,
    };
    let targets = if unknown_path && table.schema.is_none() {
        state
            .relations
            .keys()
            .filter(|key| key.1 == table.name)
            .cloned()
            .collect()
    } else {
        possible_tables::bindings(state, table)
    };
    for target in targets {
        let keys = if *only {
            vec![target.clone()]
        } else {
            resolve::inheritance_order(state, &target)
        };
        for name in removed {
            let mut affected = BTreeSet::new();
            for key in &keys {
                let Some(rel) = state.relations.get_mut(key) else {
                    continue;
                };
                let Some(col) = rel
                    .columns
                    .iter_mut()
                    .find(|col| stored_identifier(&col.name) == stored_identifier(name))
                else {
                    continue;
                };
                if key != &target && introduced.is_none() {
                    let lost = rel
                        .inherited_from
                        .iter()
                        .chain(&rel.partition_of)
                        .filter(|p| affected.contains(*p))
                        .count();
                    if col.local || lost == 0 || col.inheritance_count > lost {
                        continue;
                    }
                }
                col.possibly_displaced = true;
                affected.insert(key.clone());
            }
        }
        if let Some(name) = introduced {
            for key in keys {
                let Some(rel) = state.relations.get_mut(&key) else {
                    continue;
                };
                for col in &mut rel.columns {
                    if col.possibly_displaced
                        && stored_identifier(&col.name) == stored_identifier(name)
                    {
                        col.comment_uncertain = Some(Box::new(provenance.clone()));
                    }
                }
            }
        }
    }
}
