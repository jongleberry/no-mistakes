use super::{BTreeMap, Identity, LiveEntry, SqlColumnMetadata};
use no_mistakes_postgres_engine::{parse_postgres_expression, SchemaCatalog};
use no_mistakes_postgres_sql::{
    idents::{
        collect_ident_names, parse_relation_identity, relation_part_key, relation_suffix_key,
    },
    schema::{generated_function, generated_function_arg_columns},
};

pub(in super::super::super) fn tables(
    snapshots: &[&SchemaCatalog],
    require_primary_key: bool,
) -> BTreeMap<String, LiveEntry> {
    let mut tables = BTreeMap::new();
    for snapshot in snapshots {
        for table in snapshot.tables() {
            let Some(mut key) = parse_relation_identity(&table.name) else {
                continue;
            };
            if relation_suffix_key(&key) == key {
                if let Some(schema) = snapshot.declared_schema() {
                    key = format!("{}.{key}", relation_part_key(schema));
                }
            }
            let mut identity = Identity::inferred(&key);
            identity.visible_by_bare =
                key.starts_with("public.") || key == relation_suffix_key(&key);
            let columns: BTreeMap<_, _> = table
                .columns
                .iter()
                .map(|column| {
                    let expression = column
                        .generated
                        .as_ref()
                        .and(column.generated_expression.as_deref())
                        .and_then(parse_postgres_expression);
                    let name = column.name.clone();
                    let metadata = SqlColumnMetadata {
                        is_primary_key: table
                            .primary_key
                            .as_ref()
                            .is_some_and(|pk| pk.contains(&name)),
                        name: name.clone(),
                        type_name: None,
                        constraints: Vec::new(),
                        // Only conclusive catalog evidence can retire a configured fallback.
                        is_generated: expression.is_some()
                            && (!require_primary_key || table.primary_key.is_some()),
                        generated_expression: column.generated_expression.clone(),
                        generated_function: expression.as_ref().and_then(generated_function),
                        generated_function_arg_columns: expression
                            .as_ref()
                            .map(generated_function_arg_columns)
                            .unwrap_or_default(),
                        generated_source_columns: expression
                            .as_ref()
                            .map(collect_ident_names)
                            .unwrap_or_default(),
                    };
                    (name, metadata)
                })
                .collect();
            tables.insert(
                key.clone(),
                LiveEntry {
                    display: key,
                    identity,
                    columns: columns.into(),
                },
            );
        }
    }
    tables
}
