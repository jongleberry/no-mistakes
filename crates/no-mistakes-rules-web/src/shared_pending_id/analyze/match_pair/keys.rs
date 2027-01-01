//! A state or handler belongs to the full chain of hook invocations.
use super::{Link, Path, PathBuf, RowKey, UnitFacts, ValueSource};

pub(in super::super) type CallPath = Vec<(PathBuf, String, usize)>;

pub(super) fn binding<'a>(
    link: &Link<'a>,
    file: &Path,
    mut unit: &'a UnitFacts,
    source: &ValueSource,
) -> Option<(PathBuf, &'a UnitFacts, CallPath, ValueSource)> {
    let mut path = file.to_path_buf();
    let mut calls = Vec::new();
    let mut value = source.clone();
    loop {
        match value {
            ValueSource::HookSlot { call_id, slot } => {
                let call = unit.hook_calls.get(call_id)?;
                let key = (path.clone(), unit.name.clone(), call_id);
                if calls.contains(&key) {
                    return None;
                }
                calls.push(key);
                let ((hook_file, _), hook) = link.resolve_unit(&path, &call.target)?;
                value = hook.returns.iter().find(|r| r.key == slot)?.value.clone();
                path = hook_file;
                unit = hook;
            }
            ValueSource::GlobalBusyOf(inner) => value = *inner,
            _ => return Some((path, unit, calls, value)),
        }
    }
}

pub(super) fn compose_matches(arg_key: &RowKey, prop_path: &[String], guard_key: &RowKey) -> bool {
    match (arg_key, guard_key) {
        (RowKey::Path(a_root, a_props), RowKey::Path(g_root, g_props)) => {
            if a_root != g_root {
                return false;
            }
            let mut combined = a_props.clone();
            combined.extend(prop_path.iter().cloned());
            &combined == g_props
        }
        (RowKey::Literal(a), RowKey::Literal(g)) => prop_path.is_empty() && a == g,
        _ => false,
    }
}
