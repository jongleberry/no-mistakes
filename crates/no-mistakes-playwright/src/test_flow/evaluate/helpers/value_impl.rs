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
                if matches!(self, Self::Callback(actual) if actual.accepts_event(kind))
                    || matches!(self, Self::Closure(closure) if closure.kind.accepts_event(kind))
                {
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
pub(in crate::test_flow::evaluate) use impl_helper_value;
