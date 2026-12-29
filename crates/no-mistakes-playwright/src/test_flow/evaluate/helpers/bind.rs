use super::{HelperValue, Record};
use crate::test_flow::{BindingTarget, Param, Value};
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;
use std::{cell::Cell, rc::Rc};

/// Replaces each object-literal argument with its properties, tracking aligned
/// source expressions so spreads earlier in the argument list do not shift them.
pub(in crate::test_flow::evaluate) fn with_records<T: HelperValue>(
    sources: &[Option<&Value>],
    args: &mut [T],
    mut evaluate: impl FnMut(&Value) -> Result<T, &'static str>,
) -> Result<(), &'static str> {
    for (source, arg) in sources.iter().zip(args) {
        let Some(Value::Container(container)) = source else {
            continue;
        };
        let Some(properties) = &container.record else {
            continue;
        };
        *arg = eval_record(properties, arg.clone(), &mut evaluate)?;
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
        .map(|(key, value)| Ok((key.clone(), evaluate(value)?)))
        .collect::<Result<_, &'static str>>()?;
    Ok(T::record(Rc::new(Record {
        fields,
        written,
        escaped: Cell::new(false),
    })))
}

pub(in crate::test_flow::evaluate) fn bind<T: HelperValue>(
    params: &[Param],
    rest: Option<SymbolId>,
    args: &[T],
) -> Result<FxHashMap<SymbolId, T>, &'static str> {
    let fallback = |default: &Option<Value>| default.as_ref().map_or_else(T::absent, T::literal);
    let mut bindings = FxHashMap::default();
    for (index, param) in params.iter().enumerate() {
        match param {
            Param::Name(symbol, default) => {
                // Passing `undefined` on applies the default, like leaving it out.
                let value = args.get(index).filter(|arg| !arg.is_absent()).cloned();
                bindings.insert(*symbol, value.unwrap_or_else(|| fallback(default)));
            }
            Param::Object(fields) => {
                let arg = args.get(index).filter(|arg| !arg.is_absent());
                let record = arg.and_then(HelperValue::as_record);
                let lost = match record {
                    Some(record) => record.escaped.get() && record.any(HelperValue::carries),
                    None => arg.is_some_and(HelperValue::carries),
                };
                if lost {
                    return Err("the helper destructures a value the check cannot follow");
                }
                for (key, symbol, default) in fields {
                    let value = match record {
                        Some(record) if record.escaped.get() => {
                            arg.map_or_else(T::unknown, unknown_fill)
                        }
                        Some(record) => record
                            .get(key)
                            .filter(|value| !value.is_absent())
                            .unwrap_or_else(|| fallback(default)),
                        None => arg.map_or_else(|| fallback(default), unknown_fill),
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
        Err("could not follow destructuring of a value holding a Playwright fixture")
    } else if value.is_unknown_event() {
        Err("could not resolve the Playwright event name")
    } else {
        Ok(())
    }
}

fn unknown_fill<T: HelperValue>(value: &T) -> T {
    if value.is_opaque_fixture() {
        T::opaque_fixture()
    } else {
        match value.callback_kind() {
            crate::test_flow::CallbackKind::Safe => T::unknown(),
            kind => T::callback_marker(kind),
        }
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
                        let item = items.get(index).cloned().unwrap_or_else(T::unknown);
                        bindings.insert(*id, item);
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
                    return Err(
                        "could not follow destructuring of a value holding a Playwright fixture",
                    );
                }
                for (key, id) in fields {
                    let item = record.get(key).unwrap_or_else(|| unknown_fill(&value));
                    bindings.insert(*id, item);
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
