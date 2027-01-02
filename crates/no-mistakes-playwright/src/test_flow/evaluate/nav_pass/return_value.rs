use super::{expr::carries_fixture, NavValue};
use std::rc::Rc;

#[derive(Clone)]
pub(super) enum ReturnValue<'a> {
    None,
    Value(NavValue<'a>),
    /// The paths disagree; whether any of their values matters to the check.
    Ambiguous(bool),
}

impl ReturnValue<'_> {
    pub(super) fn join(self, other: Self) -> Self {
        match (self, other) {
            (Self::None, x) | (x, Self::None) => x,
            (Self::Ambiguous(held), other) | (other, Self::Ambiguous(held)) => {
                Self::Ambiguous(held || other.matters())
            }
            (Self::Value(a), Self::Value(b)) => {
                if same_nav_value(&a, &b) {
                    Self::Value(a)
                } else {
                    Self::Ambiguous(matters(&a) || matters(&b))
                }
            }
        }
    }

    fn matters(&self) -> bool {
        match self {
            Self::None => false,
            Self::Value(value) => matters(value),
            Self::Ambiguous(held) => *held,
        }
    }
}

/// Whether losing this value could hide something the check reports.
fn matters(value: &NavValue<'_>) -> bool {
    carries_fixture(value)
        || super::expr::is_pending_or_awaited_callback(value)
        || matches!(
            value,
            NavValue::Expect | NavValue::Assertion | NavValue::UnknownEvent
        )
}

fn same_nav_value<'a>(left: &NavValue<'a>, right: &NavValue<'a>) -> bool {
    match (left, right) {
        (NavValue::Other, NavValue::Other)
        | (NavValue::Context, NavValue::Context)
        | (NavValue::Expect, NavValue::Expect)
        | (NavValue::Assertion, NavValue::Assertion) => true,
        (NavValue::Page(a), NavValue::Page(b))
        | (NavValue::Keyboard(a), NavValue::Keyboard(b))
        | (NavValue::Mouse(a), NavValue::Mouse(b)) => a == b,
        (NavValue::Locator(a), NavValue::Locator(b))
        | (NavValue::FrameLocator(a), NavValue::FrameLocator(b)) => a.same_frame(b),
        (NavValue::Object(a), NavValue::Object(b)) => Rc::ptr_eq(a, b),
        (NavValue::Record(a), NavValue::Record(b)) => Rc::ptr_eq(a, b),
        (NavValue::Sequence(a), NavValue::Sequence(b)) => Rc::ptr_eq(a, b),
        (NavValue::Text(a), NavValue::Text(b)) => a == b,
        (NavValue::Boolean(a), NavValue::Boolean(b)) => a == b,
        (NavValue::Number(a), NavValue::Number(b)) => a == b,
        _ => false,
    }
}
