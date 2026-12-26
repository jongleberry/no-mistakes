use super::Modules;
use crate::test_flow::{CallbackKind, Function, Value};
use no_mistakes_ts_facts::fx::FxHashMap;
use std::{cell::Cell, path::Path, rc::Rc, sync::Arc};

mod arguments;
pub(super) use arguments::ExpandedArgs;
mod bind;
mod construct;
pub(in crate::test_flow::evaluate) use bind::{bind, bind_target, eval_record, with_records};
pub(in crate::test_flow::evaluate) use construct::resolve_object;

pub(super) const MAX_DEPTH: u8 = 16;
pub(super) const UNAWAITED: &str = "the helper must be awaited";
pub(super) const OPAQUE_SPREAD: &str = "could not resolve spread arguments";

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
        test(&self.written) || self.fields.values().any(test)
    }

    pub(super) fn max_callback_kind(&self, kind: fn(&T) -> CallbackKind) -> CallbackKind {
        self.fields
            .values()
            .map(kind)
            .fold(kind(&self.written), Ord::max)
    }
}

pub(super) trait HelperValue: Clone {
    fn unknown() -> Self;
    /// A parameter the call left out, which JavaScript sees as `undefined`.
    fn absent() -> Self;
    fn is_absent(&self) -> bool;
    fn is_pending_callback(&self) -> bool;
    fn is_unknown_event(&self) -> bool;
    fn opaque_fixture() -> Self;
    fn is_opaque_fixture(&self) -> bool;
    fn callback_kind(&self) -> CallbackKind;
    fn allow_event(&mut self, kind: CallbackKind);
    fn callback_marker(kind: CallbackKind) -> Self;
    fn literal(value: &Value) -> Self;
    fn record(record: Rc<Record<Self>>) -> Self;
    fn as_record(&self) -> Option<&Record<Self>>;
    fn sequence(items: Rc<[Self]>) -> Self;
    fn as_sequence(&self) -> Option<&[Self]>;
    fn carries(&self) -> bool;
    /// What a method called on this value is called on.
    fn handle(&self) -> Option<super::handles::Handle>;
}

/// Both evaluators bind parameters the same way; only their booleans differ.
macro_rules! impl_helper_value {
    ($ty:ty, $carries:path, $has_awaited_callback:path $(, $boolean:ident)?) => {
        impl $crate::test_flow::evaluate::helpers::HelperValue for $ty {
            fn unknown() -> Self {
                Self::Other
            }
            fn absent() -> Self {
                Self::Absent
            }
            fn is_pending_callback(&self) -> bool {
                matches!(self, Self::PendingCallback)
            }
            fn is_absent(&self) -> bool {
                matches!(self, Self::Absent)
            }
            fn is_unknown_event(&self) -> bool {
                matches!(self, Self::UnknownEvent)
            }
            fn opaque_fixture() -> Self {
                Self::OpaqueFixture
            }
            fn is_opaque_fixture(&self) -> bool {
                matches!(self, Self::OpaqueFixture)
            }
            fn callback_kind(&self) -> $crate::test_flow::CallbackKind {
                $has_awaited_callback(self)
            }
            fn allow_event(&mut self, kind: $crate::test_flow::CallbackKind) {
                if matches!(self, Self::Callback(actual) if *actual == kind) {
                    *self = Self::Callback($crate::test_flow::CallbackKind::Safe);
                }
            }
            fn callback_marker(kind: $crate::test_flow::CallbackKind) -> Self {
                Self::Callback(kind)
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
            fn sequence(items: std::rc::Rc<[Self]>) -> Self {
                Self::Sequence(items)
            }
            fn as_sequence(&self) -> Option<&[Self]> {
                match self {
                    Self::Sequence(items) => Some(items),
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
