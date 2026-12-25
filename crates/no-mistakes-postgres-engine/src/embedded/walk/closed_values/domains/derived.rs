//! SQL-domain rows projected from the shared derived-array evaluator.
use super::{Row, Rows};
use crate::fx::FxHashMap;
pub(super) use chain::{has_call_spread, note_spread, only_strings, shared_roots, Chains};
pub(super) use effects::{chain_has_effects, chain_has_other_effects, chain_reaches_receiver};
pub(in crate::embedded::walk) use join::join_text;
pub(super) use join::{walk_module_order, ModuleEvent};
pub(in crate::embedded::walk) use join_env::JoinEnv;
use no_mistakes_ts_facts::derived_arrays::Val;
pub(super) use no_mistakes_ts_facts::derived_arrays::{
    expression_values, Ctx, Function, Functions, Vals,
};
pub(super) use root::{chain_root, join_receiver, join_root_start, joined_object, root, Root};
mod chain;
mod effects;
mod join;
mod join_env;
mod root;

/// A set member as an identifier row: its string fields (plain or deferred
/// imported-const templates), or a bare string. Other fields are not columns,
/// so reading one abstains. Opaque field reasons are recorded per field.
fn row(value: &Val, opaque_fields: &mut FxHashMap<String, String>) -> Option<Row> {
    match value {
        Val::Str(s) => Some(Row::from_iter([(String::new(), s.clone())])),
        Val::DeferredStr(parts) => {
            let mut row = Row::default();
            row.deferred.insert(String::new(), parts.clone());
            Some(row)
        }
        Val::Obj(fields) => {
            let mut row = Row::default();
            for (key, value) in fields {
                match value {
                    Val::Str(s) => {
                        row.strings.insert(key.clone(), s.clone());
                    }
                    Val::DeferredStr(parts) => {
                        row.deferred.insert(key.clone(), parts.clone());
                    }
                    Val::Bool(flag) => {
                        row.flags.insert(key.clone(), *flag);
                    }
                    Val::Num(number) => {
                        let truthy = *number != 0.0 && !number.is_nan();
                        row.flags.insert(key.clone(), truthy);
                    }
                    Val::Null => {
                        row.flags.insert(key.clone(), false);
                    }
                    Val::Obj(_) | Val::Arr(_) => {
                        row.flags.insert(key.clone(), true);
                    }
                    Val::Opaque(reason) => {
                        opaque_fields
                            .entry(key.clone())
                            .or_insert_with(|| reason.clone());
                    }
                }
            }
            Some(row)
        }
        _ => None,
    }
}

/// Whether `field` is an own primitive property of `array`'s evaluated rows
/// and never an object or array on any row.
pub(super) fn is_primitive_field(all: &Vals, array: &str, field: &str) -> bool {
    let primitive = |v: &Val| {
        matches!(
            v,
            Val::Str(_) | Val::DeferredStr(_) | Val::Bool(_) | Val::Num(_) | Val::Null
        )
    };
    all.get(array).is_some_and(|values| {
        values.iter().all(|v| {
            matches!(v, Val::Obj(fields) if fields.iter().all(|(k, val)| k != field || primitive(val)))
        }) && values.iter().any(|v| {
            matches!(v, Val::Obj(fields) if fields.iter().any(|(k, val)| k == field && primitive(val)))
        })
    })
}

pub(super) fn rows(values: &[Val], array_name: Option<String>) -> Option<Rows> {
    let mut opaque_fields = FxHashMap::default();
    let items = values
        .iter()
        .take(64)
        .map(|v| row(v, &mut opaque_fields))
        .collect::<Option<Vec<_>>>()?;
    (!values.is_empty()).then_some(Rows::with_meta(
        items,
        values.len(),
        opaque_fields,
        array_name,
    ))
}
