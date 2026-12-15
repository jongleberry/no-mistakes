use super::{EmbeddedSqlCall, RowAccess};

pub(super) fn key_column(row: &RowAccess) -> Option<&str> {
    row.key
        .as_ref()
        .map(|(column, _)| column.as_str())
        .or_else(|| {
            row.recovered_key
                .as_ref()
                .map(|(column, _)| column.as_str())
        })
}

pub(in super::super) fn compare_keys(
    lock: &RowAccess,
    lock_call: &EmbeddedSqlCall,
    write: &RowAccess,
    write_call: &EmbeddedSqlCall,
) -> Option<bool> {
    if lock.key_identity_unproven || write.key_identity_unproven {
        return None;
    }
    if std::ptr::eq(lock_call, write_call) && lock_call.caller_transaction_id.is_none() {
        let (lock_column, lock_key) = lock.key.as_ref()?;
        let (write_column, write_key) = write.key.as_ref()?;
        if lock_key.starts_with([':', '?']) || write_key.starts_with([':', '?']) {
            return None;
        }
        return (lock_column == write_column).then_some(lock_key == write_key);
    }
    let (lock_column, lock_key) = proven_key(lock, lock_call)?;
    let (write_column, write_key) = proven_key(write, write_call)?;
    if lock_column != write_column {
        return None;
    }
    compare_proven_values(&lock_key, &write_key)
}

pub(super) fn compare_proven_values(left: &str, right: &str) -> Option<bool> {
    if left == right {
        return Some(true);
    }
    (left.starts_with("literal:") && right.starts_with("literal:")).then_some(false)
}

pub(in super::super) fn proven_key<'a>(
    row: &'a RowAccess,
    call: &EmbeddedSqlCall,
) -> Option<(&'a str, String)> {
    if row.key_identity_unproven {
        return None;
    }
    let has_bound_origins = call.caller_transaction_id.is_some()
        || (call.executor_transaction_known
            && call.transaction_id.is_some()
            && call.bound_value_sql.is_some());
    if let Some((column, at)) = row.recovered_key.as_ref().filter(|_| has_bound_origins) {
        return Some((column, recovered_binding(call, *at)?));
    }
    let (column, value) = row.key.as_ref()?;
    Some((column, identity(value, call)?))
}

pub(super) fn transaction_key(row: &RowAccess, call: &EmbeddedSqlCall) -> Option<String> {
    if row.key_identity_unproven {
        return None;
    }
    row.recovered_key
        .as_ref()
        .and_then(|(_, at)| recovered_binding(call, *at))
        .or_else(|| identity(&row.key.as_ref()?.1, call))
}

fn recovered_binding(call: &EmbeddedSqlCall, at: (u32, u32)) -> Option<String> {
    if call.bound_value_sql != call.sql_text {
        return None;
    }
    call.bound_value_origins
        .iter()
        .find_map(|&(line, column, id)| ((line, column) == at).then(|| format!("binding:{id}")))
}

pub(in super::super) fn stable_prelock_key(row: &RowAccess, call: &EmbeddedSqlCall) -> bool {
    row.key.as_ref().is_some_and(|(_, value)| {
        if value.starts_with('$') {
            parameter_index(value)
                .and_then(|index| call.stable_prelock_parameters.get(index))
                .copied()
                == Some(true)
        } else {
            !value.starts_with([':', '?'])
        }
    })
}

fn parameter_index(value: &str) -> Option<usize> {
    value
        .strip_prefix('$')?
        .parse::<usize>()
        .ok()?
        .checked_sub(1)
}

pub(super) fn identity(value: &str, call: &EmbeddedSqlCall) -> Option<String> {
    if value.starts_with([':', '?']) {
        return None;
    }
    if let Some(index) = parameter_index(value) {
        return call.bound_parameters.get(index)?.clone();
    }
    Some(format!("literal:{value}"))
}

pub(in super::super) fn constant_key(
    keys: &[no_mistakes_postgres_engine::statements::lock_writes::AdvisoryKey],
    call: &EmbeddedSqlCall,
) -> Option<String> {
    use no_mistakes_postgres_engine::statements::lock_writes::AdvisoryKey;
    fn resolve(key: &AdvisoryKey, call: &EmbeddedSqlCall) -> Option<String> {
        match key {
            AdvisoryKey::Constant(value) => Some(value.clone()),
            AdvisoryKey::Parameter(value) => identity(value, call)?
                .strip_prefix("literal:")
                .map(str::to_owned),
            AdvisoryKey::Hash(name, args) => Some(format!(
                "{name}({})",
                args.iter()
                    .map(|key| resolve(key, call))
                    .collect::<Option<Vec<_>>>()?
                    .join(", ")
            )),
        }
    }
    keys.iter()
        .map(|key| resolve(key, call))
        .collect::<Option<Vec<_>>>()
        .map(|keys| keys.join(", "))
}
