use super::super::handles::{Handle, INLINE_CALLBACK};
use super::{CallbackKind, HelperValue, Value};

/// The expanded arguments of one call, aligned with their original expressions.
#[derive(Clone)]
pub(in crate::test_flow::evaluate) struct ExpandedArgs<'v, T> {
    pub evaluated: Vec<T>,
    pub sources: Vec<Option<&'v Value>>,
    pub opaque_spread: bool,
    pub awaited: bool,
}

impl<T: HelperValue> ExpandedArgs<'_, T> {
    pub(in crate::test_flow::evaluate) fn escape_records(&self) {
        for record in self.evaluated.iter().filter_map(HelperValue::as_record) {
            record.escape();
        }
    }

    pub(in crate::test_flow::evaluate) fn member(
        &mut self,
        receiver: &T,
        method: &str,
        awaited: bool,
        has_callback: fn(&T) -> bool,
    ) -> Result<(), &'static str> {
        if receiver.handle() == Some(Handle::Page) && !self.opaque_spread {
            if let Some((slot, event)) =
                event_argument(method, self.sources.first().copied().flatten())
            {
                if let Some(value) = self.evaluated.get_mut(slot) {
                    value.allow_event(event);
                }
            }
        }
        if awaited && self.evaluated.iter().any(has_callback) {
            return Err(INLINE_CALLBACK);
        }
        Ok(())
    }
}

fn event_argument(method: &str, first: Option<&Value>) -> Option<(usize, CallbackKind)> {
    match method {
        "waitForResponse" => Some((0, CallbackKind::Response)),
        "waitForRequest" => Some((0, CallbackKind::Request)),
        "route" => Some((1, CallbackKind::Route)),
        "on" | "once" | "addListener" | "prependListener" | "waitForEvent" => {
            let Value::Text(name) = first? else {
                return None;
            };
            match name.as_ref() {
                "dialog" => Some((1, CallbackKind::Dialog)),
                "response" => Some((1, CallbackKind::Response)),
                "request" => Some((1, CallbackKind::Request)),
                _ => None,
            }
        }
        _ => None,
    }
}
