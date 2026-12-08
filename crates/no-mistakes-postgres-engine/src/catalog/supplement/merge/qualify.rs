use super::super::coverage::output_key;
use crate::catalog::snapshot::Snapshot;

pub(super) fn qualify_unscoped_observed_keys(source: &mut Snapshot, observed: &str) {
    for table in source.tables.values_mut() {
        if let Some(parent) = &mut table.partition_of {
            *parent = output_key(parent, Some(observed), None);
        }
        for parent in &mut table.inherited_from {
            *parent = output_key(parent, Some(observed), None);
        }
        for foreign_key in table.foreign_keys.values_mut() {
            foreign_key.referenced_table =
                output_key(&foreign_key.referenced_table, Some(observed), None);
        }
    }
    source.functions = std::mem::take(&mut source.functions)
        .into_iter()
        .map(|(key, value)| {
            (
                format!(
                    "{}.{key}",
                    no_mistakes_postgres_sql::idents::pg_quote_ident(observed)
                ),
                value,
            )
        })
        .collect();
}
