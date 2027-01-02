use super::Modules;
use crate::test_flow::{CallbackKind, Function, Value};
use no_mistakes_ts_facts::fx::FxHashMap;
use std::{cell::Cell, path::Path, rc::Rc, sync::Arc};

mod arguments;
pub(super) use arguments::ExpandedArgs;
mod bind;
mod construct;
mod resolve;
mod static_val;
pub(super) use bind::{bind, bind_target, eval_record, rest_item, with_records};
pub(in crate::test_flow::evaluate) use construct::resolve_object;
pub(super) use resolve::resolve;
pub(super) use static_val::static_to_value;

pub(super) const MAX_DEPTH: u8 = 16;
pub(super) const UNAWAITED: &str = "the helper must be awaited";
pub(super) const OPAQUE_SPREAD: &str = "could not resolve spread arguments";

/// The object literal passed to a helper. Escaping to an unknown call clears
/// knowledge of its properties.
pub(super) struct Record<T> {
    fields: FxHashMap<Arc<str>, T>,
    written: T,
    escaped: Cell<bool>,
}

impl<T: Clone> Record<T> {
    pub(super) fn empty(written: T) -> Self {
        Self {
            fields: FxHashMap::default(),
            written,
            escaped: Cell::new(false),
        }
    }

    pub(super) fn get(&self, key: &str) -> Option<T> {
        self.fields
            .get(key)
            .filter(|_| !self.escaped.get())
            .cloned()
    }

    pub(super) fn written(&self) -> Option<&T> {
        (!self.escaped.get()).then_some(&self.written)
    }

    pub(super) fn is_escaped(&self) -> bool {
        self.escaped.get()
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

pub(in crate::test_flow::evaluate) fn escape_value<T: HelperValue>(value: &T) {
    if let Some(record) = value.as_record() {
        if !record.escaped.replace(true) {
            for field in record.fields.values() {
                escape_value(field);
            }
            escape_value(&record.written);
        }
    } else if let Some(items) = value.as_sequence() {
        for item in items {
            escape_value(item);
        }
    }
}

pub(in crate::test_flow::evaluate) fn is_object_proto_key(name: &str) -> bool {
    matches!(
        name,
        "constructor"
            | "toString"
            | "valueOf"
            | "hasOwnProperty"
            | "isPrototypeOf"
            | "propertyIsEnumerable"
            | "toLocaleString"
            | "__proto__"
            | "__defineGetter__"
            | "__defineSetter__"
            | "__lookupGetter__"
            | "__lookupSetter__"
    )
}

pub(super) trait HelperValue: Clone {
    fn unknown() -> Self;
    fn absent() -> Self;
    fn is_absent(&self) -> bool;
    fn is_defined(&self) -> bool;
    fn is_pending_callback(&self) -> bool;
    fn is_unknown_event(&self) -> bool;
    fn opaque_fixture() -> Self;
    fn is_opaque_fixture(&self) -> bool;
    fn callback_kind(&self) -> CallbackKind;
    fn allow_event(&mut self, kind: CallbackKind);
    fn callback_marker(kind: CallbackKind) -> Self;
    fn literal(value: &Value) -> Self;
    fn text(value: Arc<str>) -> Self;
    fn number(value: f64) -> Self;
    fn boolean(value: bool) -> Self;
    fn record(record: Rc<Record<Self>>) -> Self;
    fn empty_record() -> Self {
        Self::record(Rc::new(Record::empty(Self::unknown())))
    }
    fn as_record(&self) -> Option<&Record<Self>>;
    fn sequence(items: Rc<[Self]>) -> Self;
    fn as_sequence(&self) -> Option<&[Self]>;
    fn carries(&self) -> bool;
    fn handle(&self) -> Option<super::handles::Handle>;
}

macro_rules! impl_helper_value {
    ($ty:ty, $carries:path, $has_awaited_callback:path, $boolean:ident) => {
        impl $crate::test_flow::evaluate::helpers::HelperValue for $ty {
            fn unknown() -> Self { Self::Other }
            fn absent() -> Self { Self::Absent }
            fn is_pending_callback(&self) -> bool { matches!(self, Self::PendingCallback) }
            fn is_absent(&self) -> bool { matches!(self, Self::Absent) }
            fn is_defined(&self) -> bool {
                !matches!(self, Self::Absent | Self::Other | Self::OpaqueFixture | Self::UnknownEvent)
            }
            fn is_unknown_event(&self) -> bool { matches!(self, Self::UnknownEvent) }
            fn opaque_fixture() -> Self { Self::OpaqueFixture }
            fn is_opaque_fixture(&self) -> bool { matches!(self, Self::OpaqueFixture) }
            fn callback_kind(&self) -> $crate::test_flow::CallbackKind {
                $has_awaited_callback(self)
            }
            fn allow_event(&mut self, kind: $crate::test_flow::CallbackKind) {
                if matches!(self, Self::Callback(actual) if actual.accepts_event(kind)) {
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
                    $crate::test_flow::Value::Boolean(value) => Self::$boolean(*value),
                    _ => Self::Other,
                }
            }
            fn text(value: std::sync::Arc<str>) -> Self { Self::Text(value) }
            fn number(value: f64) -> Self { Self::Number(value) }
            fn boolean(value: bool) -> Self { Self::$boolean(value) }
            fn record(
                record: std::rc::Rc<$crate::test_flow::evaluate::helpers::Record<Self>>,
            ) -> Self {
                Self::Record(record)
            }
            fn as_record(&self) -> Option<&$crate::test_flow::evaluate::helpers::Record<Self>> {
                match self { Self::Record(record) => Some(record), _ => None }
            }
            fn sequence(items: std::rc::Rc<[Self]>) -> Self { Self::Sequence(items) }
            fn as_sequence(&self) -> Option<&[Self]> {
                match self { Self::Sequence(items) => Some(items), _ => None }
            }
            fn carries(&self) -> bool { $carries(self) }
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

pub(super) fn navigation_status<T: HelperValue>(
    bindings: &FxHashMap<oxc_semantic::SymbolId, T>,
    page: oxc_semantic::SymbolId,
    reply: oxc_semantic::SymbolId,
) -> Result<T, &'static str> {
    if bindings.get(&page).and_then(HelperValue::handle) == Some(super::handles::Handle::Page)
        && bindings.contains_key(&reply)
    {
        Ok(T::unknown())
    } else {
        Err("could not prove the optional status receiver is a navigation response")
    }
}
