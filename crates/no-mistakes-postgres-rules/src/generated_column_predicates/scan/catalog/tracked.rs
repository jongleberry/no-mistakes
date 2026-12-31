use super::super::CompiledOptions;
use super::{LiveColumns, LiveTable, Tracked};

pub(super) fn tracked_for_table(
    identity: &str,
    table: &LiveTable,
    opts: &CompiledOptions,
    tracked: &mut Vec<Tracked>,
) {
    let columns = table.columns.as_ref();
    let keys: Vec<_> = columns
        .iter()
        .filter(|(_, column)| column.is_primary_key)
        .map(|(name, _)| name)
        .collect();
    for (column_name, column) in columns {
        let Some(function) = column.generated_function.as_deref() else {
            continue;
        };
        if !opts
            .functions
            .iter()
            .any(|name| name.eq_ignore_ascii_case(function))
        {
            continue;
        }
        let [source] = column.generated_function_arg_columns.as_slice() else {
            continue;
        };
        if opts.require_primary_key && !(keys.len() == 1 && keys[0] == source) {
            continue;
        }
        tracked.push(Tracked {
            table: table.display.clone(),
            identity: identity.to_string(),
            unique_owner: None,
            column: column_name.clone(),
            source: source.clone(),
            function: Some(function.to_string()),
        });
    }
}

pub(in super::super) fn tracked_columns(
    live: &LiveColumns,
    opts: &CompiledOptions,
) -> Vec<Tracked> {
    let mut tracked = Vec::new();
    for (identity, table) in live {
        tracked_for_table(identity, table, opts, &mut tracked);
    }
    for extra in &opts.extras {
        let table = extra.table.trim().to_ascii_lowercase();
        let column = extra.column.trim().to_ascii_lowercase();
        let (identity, unique_owner) =
            if no_mistakes_postgres_sql::idents::relation_suffix_key(&table) == table
                && !live.contains_key(&table)
            {
                let mut owners = live.iter().filter(|(key, _)| {
                    !key.starts_with("pg_temp.")
                        && no_mistakes_postgres_sql::idents::relation_suffix_key(key) == table
                });
                match (owners.next(), owners.next()) {
                    (Some((owner, entry)), None) if entry.created_unqualified => {
                        (owner.clone(), None)
                    }
                    (Some((owner, _)), None) if *owner == format!("public.{table}") => {
                        (table.clone(), Some(owner.clone()))
                    }
                    _ => (table.clone(), None),
                }
            } else {
                (table.clone(), None)
            };
        if tracked
            .iter()
            .any(|item| (item.identity == identity || item.table == table) && item.column == column)
        {
            continue;
        }
        let unique_owner = unique_owner.filter(|owner| {
            !tracked
                .iter()
                .any(|item| item.identity == *owner && item.column == column)
        });
        tracked.push(Tracked {
            identity,
            unique_owner,
            table,
            column,
            source: extra.source_column.trim().to_ascii_lowercase(),
            function: None,
        });
    }
    tracked
}

pub(super) fn tracked_extras_for_temp(
    identity: &str,
    opts: &CompiledOptions,
    tracked: &mut Vec<Tracked>,
) {
    for extra in &opts.extras {
        let table = extra.table.trim().to_ascii_lowercase();
        let column = extra.column.trim().to_ascii_lowercase();
        if table != identity || tracked.iter().any(|item| item.column == column) {
            continue;
        }
        tracked.push(Tracked {
            identity: identity.to_string(),
            unique_owner: None,
            table,
            column,
            source: extra.source_column.trim().to_ascii_lowercase(),
            function: None,
        });
    }
}
