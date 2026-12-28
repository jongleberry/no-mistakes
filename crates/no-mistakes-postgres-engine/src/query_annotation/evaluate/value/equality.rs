use super::{Value, Values};
use crate::fx::FxHashSet;
type Seen = FxHashSet<(*const (), *const ())>;
#[cfg(not(test))]
mod hooks;
#[cfg(test)]
#[path = "equality/test_hooks.rs"]
mod hooks;
mod prefix_order;

// Shared Scope snapshots can return the very same Value reference. Avoid descending
// into strings and record labels; distinct references retain structural equality.
impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        self.equal(other, &mut Seen::default())
    }
}

impl PartialEq for Values {
    fn eq(&self, other: &Self) -> bool {
        self.equal(other, &mut Seen::default())
    }
}
impl Eq for Values {}

impl Values {
    fn equal(&self, other: &Self, seen: &mut Seen) -> bool {
        let pair = (self.identity(), other.identity());
        // Equality short-circuits on the first mismatch. All previously
        // completed pairs in this comparison must therefore have agreed.
        pair.0 == pair.1
            || !seen.insert(pair)
            || (self.len() == other.len()
                && self
                    .iter()
                    .zip(other.iter())
                    .all(|(left, right)| left.equal(right, seen)))
    }
}

impl Value {
    fn equal(&self, other: &Self, seen: &mut Seen) -> bool {
        if hooks::identity!(self, other) {
            return true;
        }
        hooks::fallback!();
        // Keep this exhaustive so new variants must explicitly choose their comparator.
        match self {
            Self::Prefix(..) | Self::Evaluated(..) | Self::Record(..) | Self::Function(..) => {
                composite(self, other, seen)
            }
            Self::Promise(_)
            | Self::Aggregate(_)
            | Self::References(_)
            | Self::Object(_)
            | Self::Joined(_)
            | Self::Possible(_) => nested(self, other, seen),
            Self::Arguments(_)
            | Self::Array(_)
            | Self::Number(_)
            | Self::Boolean(_)
            | Self::Failure(_) => scalar(self, other),
            Self::Unknown => matches!(other, Self::Unknown),
            Self::Primitive => matches!(other, Self::Primitive),
            Self::Unsupported => matches!(other, Self::Unsupported),
            Self::SlotDeletion => matches!(other, Self::SlotDeletion),
        }
    }
}
fn composite(a: &Value, b: &Value, seen: &mut Seen) -> bool {
    match (a, b) {
        (Value::Prefix(a, b, c), Value::Prefix(a2, b2, c2)) => {
            hooks::prefix!(a, b, c, a2, b2, c2)
        }
        (Value::Evaluated(a, b), Value::Evaluated(a2, b2)) => b == b2 && a.equal(a2, seen),
        (Value::Record(a, b), Value::Record(a2, b2)) => b == b2 && a.equal(a2, seen),
        (Value::Function(a, b, c), Value::Function(a2, b2, c2)) => a == a2 && b == b2 && c == c2,
        _ => false,
    }
}
fn nested(a: &Value, b: &Value, seen: &mut Seen) -> bool {
    match (a, b) {
        (Value::Promise(a), Value::Promise(b)) => a.equal(b, seen),
        (Value::Aggregate(a), Value::Aggregate(b))
        | (Value::References(a), Value::References(b))
        | (Value::Object(a), Value::Object(b))
        | (Value::Joined(a), Value::Joined(b))
        | (Value::Possible(a), Value::Possible(b)) => a.equal(b, seen),
        _ => false,
    }
}
fn scalar(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Arguments(a), Value::Arguments(b)) | (Value::Array(a), Value::Array(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => a == b,
        (Value::Boolean(a), Value::Boolean(b)) => a == b,
        (Value::Failure(a), Value::Failure(b)) => a == b,
        _ => false,
    }
}
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
