use super::{HelperValue, Record};
use crate::test_flow::{BindingTarget, Param, ParamDefault, Value};
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;
use std::{cell::Cell, rc::Rc};

const OPAQUE_DEFAULT: &str = "the helper has a parameter default the check cannot follow";
const FIXTURE_DESTRUCT: &str =
    "could not follow destructuring of a value holding a Playwright fixture";

/// Replaces each object-literal argument with its properties.
pub(in crate::test_flow::evaluate) fn with_records<T: HelperValue>(
    sources: &[Option<&Value>],
    args: &mut [T],
    mut evaluate: impl FnMut(&Value) -> Result<T, &'static str>,
) -> Result<(), &'static str> {
    for (source, arg) in sources.iter().zip(args) {
        if let Some(Value::Container(c)) = source {
            if let Some(props) = &c.record {
                *arg = eval_record(props, arg.clone(), &mut evaluate)?;
            }
        }
    }
    Ok(())
}

pub(in crate::test_flow::evaluate) fn eval_record<T: HelperValue>(
    properties: &[(std::sync::Arc<str>, Value)],
    written: T,
    evaluate: &mut impl FnMut(&Value) -> Result<T, &'static str>,
) -> Result<T, &'static str> {
    let fields = properties
        .iter()
        .map(|(k, v)| Ok((k.clone(), eval_value_record(v, evaluate)?)))
        .collect::<Result<_, &'static str>>()?;
    Ok(T::record(Rc::new(Record {
        fields,
        written,
        escaped: Cell::new(false),
    })))
}

fn eval_value_record<T: HelperValue>(
    value: &Value,
    evaluate: &mut impl FnMut(&Value) -> Result<T, &'static str>,
) -> Result<T, &'static str> {
    let result = evaluate(value)?;
    if let Value::Container(c) = value {
        if let Some(props) = c.record.as_deref().filter(|_| !result.carries()) {
            return eval_record(props, result, evaluate);
        }
    }
    Ok(result)
}

fn resolve_param<T: HelperValue>(
    value: Option<T>,
    default: &ParamDefault,
    map: impl FnOnce(T) -> T,
) -> Result<T, &'static str> {
    match (value, default) {
        (Some(val), ParamDefault::Opaque) if val.is_defined() => Ok(map(val)),
        (_, ParamDefault::Opaque) => Err(OPAQUE_DEFAULT),
        (Some(val), _) => Ok(map(val)),
        (None, ParamDefault::None) => Ok(T::absent()),
        (None, ParamDefault::Literal(value)) => Ok(T::literal(value)),
        (None, ParamDefault::EmptyObject) => Ok(T::empty_record()),
    }
}

fn unknown_field<T: HelperValue>(
    arg: Option<&T>,
    default: &ParamDefault,
) -> Result<T, &'static str> {
    if matches!(default, ParamDefault::Opaque) {
        return Err(OPAQUE_DEFAULT);
    }
    resolve_param(arg.cloned(), default, |v| unknown_fill(&v))
}

pub(in crate::test_flow::evaluate) fn bind<T: HelperValue>(
    params: &[Param],
    rest: Option<SymbolId>,
    args: &[T],
) -> Result<FxHashMap<SymbolId, T>, &'static str> {
    let mut bindings = FxHashMap::default();
    for (index, param) in params.iter().enumerate() {
        match param {
            Param::Name(symbol, default) => {
                // Passing `undefined` on applies the default, like leaving it out.
                let arg = args.get(index).filter(|arg| !arg.is_absent()).cloned();
                bindings.insert(*symbol, resolve_param(arg, default, |v| v)?);
            }
            Param::Object(fields) => {
                let arg = args.get(index).filter(|arg| !arg.is_absent());
                let record = arg.and_then(HelperValue::as_record);
                let lost = record.map_or_else(
                    || arg.is_some_and(HelperValue::carries),
                    |r| r.escaped.get() && r.any(HelperValue::carries),
                );
                if lost {
                    return Err("the helper destructures a value the check cannot follow");
                }
                for (key, symbol, default) in fields {
                    let value = match record {
                        Some(r) if r.escaped.get() => unknown_field(arg, default)?,
                        Some(r) => match r.get(key).filter(|v| !v.is_absent()) {
                            None if super::is_object_proto_key(key) => unknown_field(arg, default)?,
                            field => resolve_param(field, default, |v| v)?,
                        },
                        None => unknown_field(arg, default)?,
                    };
                    bindings.insert(*symbol, value);
                }
            }
        }
    }
    if let Some(rest_symbol) = rest {
        let tail = args.get(params.len()..).unwrap_or(&[]);
        bindings.insert(rest_symbol, T::sequence(Rc::from(tail)));
    }
    Ok(bindings)
}

pub(in crate::test_flow::evaluate) fn rest_item<T: HelperValue>(
    binding: Option<&T>,
    index: usize,
) -> Result<T, &'static str> {
    binding
        .and_then(HelperValue::as_sequence)
        .and_then(|items| items.get(index))
        .cloned()
        .ok_or("could not resolve the rest argument at this index")
}

fn reject_opaque_destructure<T: HelperValue>(value: &T) -> Result<(), &'static str> {
    if value.carries() {
        Err(FIXTURE_DESTRUCT)
    } else if value.is_unknown_event() {
        Err("could not resolve the Playwright event name")
    } else {
        Ok(())
    }
}

fn unknown_fill<T: HelperValue>(value: &T) -> T {
    if value.is_opaque_fixture() {
        return T::opaque_fixture();
    }
    match value.callback_kind() {
        crate::test_flow::CallbackKind::Safe => T::unknown(),
        kind => T::callback_marker(kind),
    }
}

pub(in crate::test_flow::evaluate) fn bind_target<T: HelperValue>(
    bindings: &mut FxHashMap<SymbolId, T>,
    target: &BindingTarget,
    value: T,
) -> Result<(), &'static str> {
    // Assigning an already-started call cannot defer its effects.
    if super::super::contains_pending_callback(&value) {
        return Err(super::super::handles::INLINE_CALLBACK);
    }
    match target {
        BindingTarget::Name(id) => {
            bindings.insert(*id, value);
        }
        BindingTarget::Array(slots) => {
            if let Some(items) = value.as_sequence() {
                for (index, slot) in slots.iter().enumerate() {
                    if let Some(id) = slot {
                        bindings.insert(*id, items.get(index).cloned().unwrap_or_else(T::unknown));
                    }
                }
            } else {
                reject_opaque_destructure(&value)?;
                for id in slots.iter().flatten() {
                    bindings.insert(*id, unknown_fill(&value));
                }
            }
        }
        BindingTarget::Object(fields) => {
            if let Some(record) = value.as_record() {
                if record.escaped.get() && record.any(HelperValue::carries) {
                    return Err(FIXTURE_DESTRUCT);
                }
                for (key, id) in fields {
                    bindings.insert(*id, record.get(key).unwrap_or_else(|| unknown_fill(&value)));
                }
            } else {
                reject_opaque_destructure(&value)?;
                for (_, id) in fields {
                    bindings.insert(*id, unknown_fill(&value));
                }
            }
        }
    }
    Ok(())
}
