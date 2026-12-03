use super::live::{LiveColumn, LiveTable, LiveTables};
use crate::codebase::postgres::idents::{
    parse_relation_identity, relation_part_key, relation_suffix_name,
};
use crate::codebase::postgres::SchemaCatalog;

pub(crate) fn apply_snapshot<'a>(tables: &mut LiveTables<'a>, catalog: &'a SchemaCatalog) {
    for table in catalog.tables() {
        let Some(mut key) = parse_relation_identity(&table.name) else {
            continue;
        };
        let bare = relation_suffix_name(&key);
        let bare_key = relation_part_key(&bare);
        if key == bare_key {
            if let Some(schema) = catalog.declared_schema() {
                tables.remove(&key);
                key = format!("{}.{key}", relation_part_key(schema));
            }
        }
        let name = table.name.as_str();
        let columns = table
            .columns
            .iter()
            .map(|column| LiveColumn {
                name: column.name.as_str(),
                generated: column.generated.is_some(),
            })
            .collect();
        tables.insert(
            key,
            LiveTable {
                name,
                columns,
                complete: true,
                ordered: table.columns.iter().enumerate().all(|(index, column)| {
                    column.ordinal_position as usize == index + 1
                }),
                temporary: false,
            },
        );
    }
}
