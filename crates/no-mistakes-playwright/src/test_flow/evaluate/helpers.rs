use super::Modules;
use crate::test_flow::{Function, Param, Value};
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;
use std::{cell::Cell, path::Path, rc::Rc, sync::Arc};

pub(super) const MAX_DEPTH: u8 = 16;
pub(super) const UNAWAITED: &str = "the helper must be awaited";

/// The object literal passed to a helper. A call the check does not follow can
/// change it, so when it is an argument of such a call, or the receiver of one,
/// its properties are no longer known. Passing it to `new`, or inside another
/// literal, is not tracked.
pub(super) struct Record<T> {
    fields: FxHashMap<Arc<str>, T>,
    /// The value of the literal itself, such as its `trial` option.
    written: T,
    escaped: Cell<bool>,
}

impl<T: Clone> Record<T> {
    pub(super) fn get(&self, key: &str) -> Option<T> {
        self.fields
            .get(key)
            .filter(|_| !self.escaped.get())
            .cloned()
    }

    pub(super) fn written(&self) -> Option<&T> {
        (!self.escaped.get()).then_some(&self.written)
    }

    pub(super) fn escape(&self) {
        self.escaped.set(true);
    }

    pub(super) fn any(&self, test: fn(&T) -> bool) -> bool {
        self.fields.values().any(test)
    }
}

pub(super) trait HelperValue: Clone {
    fn unknown() -> Self;
    /// A parameter the call left out, which JavaScript sees as `undefined`.
    fn absent() -> Self;
    fn is_absent(&self) -> bool;
    fn literal(value: &Value) -> Self;
    fn record(record: Rc<Record<Self>>) -> Self;
    fn as_record(&self) -> Option<&Record<Self>>;
    fn carries(&self) -> bool;
    /// What a method called on this value is called on.
    fn handle(&self) -> Option<super::handles::Handle>;
}

/// The arguments of one call, as written and as evaluated.
pub(super) struct Arguments<'v, T> {
    pub values: &'v [Value],
    pub evaluated: Vec<T>,
    pub awaited: bool,
}

/// Both evaluators bind parameters the same way; only their booleans differ.
macro_rules! impl_helper_value {
    ($ty:ty, $carries:path $(, $boolean:ident)?) => {
        impl $crate::test_flow::evaluate::helpers::HelperValue for $ty {
            fn unknown() -> Self {
                Self::Other
            }
            fn absent() -> Self {
                Self::Absent
            }
            fn is_absent(&self) -> bool {
                matches!(self, Self::Absent)
            }
            fn literal(value: &$crate::test_flow::Value) -> Self {
                match value {
                    $crate::test_flow::Value::Text(text) => Self::Text(text.clone()),
                    $crate::test_flow::Value::Number(number) => Self::Number(*number),
                    $($crate::test_flow::Value::Boolean(value) => Self::$boolean(*value),)?
                    _ => Self::Other,
                }
            }
            fn record(
                record: std::rc::Rc<$crate::test_flow::evaluate::helpers::Record<Self>>,
            ) -> Self {
                Self::Record(record)
            }
            fn as_record(&self) -> Option<&$crate::test_flow::evaluate::helpers::Record<Self>> {
                match self {
                    Self::Record(record) => Some(record),
                    _ => None,
                }
            }
            fn carries(&self) -> bool {
                $carries(self)
            }
            fn handle(&self) -> Option<$crate::test_flow::evaluate::handles::Handle> {
                use $crate::test_flow::evaluate::handles::Handle;
                match self {
                    Self::Page(_) => Some(Handle::Page),
                    Self::Context => Some(Handle::Context),
                    Self::Locator(_) => Some(Handle::Locator),
                    Self::Other => Some(Handle::Unknown),
                    _ => None,
                }
            }
        }
    };
}
pub(super) use impl_helper_value;

/// Replaces each object-literal argument with its properties.
pub(super) fn with_records<T: HelperValue>(
    values: &[Value],
    args: &mut [T],
    mut evaluate: impl FnMut(&Value) -> Result<T, &'static str>,
) -> Result<(), &'static str> {
    for (value, arg) in values.iter().zip(args) {
        let Value::Container(container) = value else {
            continue;
        };
        let Some(properties) = &container.record else {
            continue;
        };
        let fields = properties
            .iter()
            .map(|(key, value)| Ok((key.clone(), evaluate(value)?)))
            .collect::<Result<_, &'static str>>()?;
        *arg = T::record(Rc::new(Record {
            fields,
            written: arg.clone(),
            escaped: Cell::new(false),
        }));
    }
    Ok(())
}

pub(super) fn bind<T: HelperValue>(
    params: &[Param],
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
                        Some(record) if record.escaped.get() => T::unknown(),
                        Some(record) => record
                            .get(key)
                            .filter(|value| !value.is_absent())
                            .unwrap_or_else(|| fallback(default)),
                        None if arg.is_none() => fallback(default),
                        None => T::unknown(),
                    };
                    bindings.insert(*symbol, value);
                }
            }
        }
    }
    Ok(bindings)
}

pub(super) type Followable<'a> = Result<(&'a Path, &'a Function), &'static str>;

/// The name of a called identifier or import, and the function it resolves to.
/// No function means the call is not one the check can follow at all.
pub(super) fn resolve<'a>(
    modules: &dyn Modules<'a>,
    file: &'a Path,
    callee: &Value,
) -> (Option<Arc<str>>, Option<Followable<'a>>) {
    let function = |file: &'a Path, local: &str| {
        let lowered = modules.file_facts(file)?.functions.get(local)?;
        Some(match lowered {
            Ok(function) => Ok((file, function)),
            Err(reason) => Err(*reason),
        })
    };
    match callee {
        Value::Binding(symbol) => {
            let binding = modules
                .file_facts(file)
                .and_then(|facts| facts.names.get(symbol));
            let target = binding
                .filter(|(_, top_level)| *top_level)
                .and_then(|(name, _)| function(file, name));
            (binding.map(|(name, _)| name.clone()), target)
        }
        Value::Import(import) => {
            let target = modules
                .export(file, import)
                .and_then(|(file, local)| function(file, local));
            let name = if import.name.as_ref() == "default" {
                format!("default import of {}", import.specifier)
            } else {
                import.name.to_string()
            };
            (Some(name.into()), target)
        }
        _ => (None, None),
    }
}
