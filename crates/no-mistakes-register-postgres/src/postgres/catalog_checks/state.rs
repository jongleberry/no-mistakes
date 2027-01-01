use super::{BTreeMap, CheckFactMap, Path, Result, SchemaState};
use crate::CheckFactMapPostgresExt as _;
use no_mistakes_core::codebase::ts_source::relative_slash_path;

pub(super) fn migration_state<'a>(
    root: &Path,
    facts: &CheckFactMap,
    states: &'a mut BTreeMap<Vec<String>, SchemaState>,
    patterns: &[String],
) -> Result<&'a SchemaState> {
    use std::collections::btree_map::Entry;
    let entry = match states.entry(patterns.to_vec()) {
        Entry::Occupied(entry) => return Ok(entry.into_mut()),
        Entry::Vacant(entry) => entry,
    };
    let paths = if patterns.is_empty() {
        Vec::new()
    } else {
        super::super::postgres_sql_paths(
            root,
            &facts.files,
            &super::super::PostgresSchemaOptions {
                sql_include: patterns.to_vec(),
            },
        )?
    };
    let files = paths
        .iter()
        .map(|path| {
            Ok((
                relative_slash_path(root, path),
                facts.postgres_schema_file(path)?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let named: Vec<_> = files
        .iter()
        .map(|(name, facts)| (name.as_str(), *facts))
        .collect();
    Ok(entry.insert(SchemaState::from_named_files(&named)))
}
