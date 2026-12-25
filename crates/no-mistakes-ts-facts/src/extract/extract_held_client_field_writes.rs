//! Where the methods of a class may put another value in one of its fields.

use super::HeldFieldWrite;
use rustc_hash::FxHashMap;
use std::collections::BTreeSet;

/// What one method, or one arrow property, writes and which methods it calls on `this`.
#[derive(Debug, Default)]
pub(super) struct MethodWrites {
    pub(super) name: String,
    /// End of the method. A write counts from its own end to here.
    pub(super) until: u32,
    /// Fields, each with the end of the assignment.
    pub(super) writes: Vec<(String, u32)>,
    /// Methods of the same instance, each with the end of the call.
    pub(super) calls: Vec<(String, u32)>,
}

/// The writes of a class. A call such as `this.reset()` counts as a write of every field
/// that `reset` writes, directly or through another method of the class.
pub(super) fn field_writes(class: u32, methods: &[MethodWrites]) -> Vec<HeldFieldWrite> {
    let mut written: FxHashMap<&str, BTreeSet<&str>> = FxHashMap::default();
    for method in methods.iter().filter(|method| !method.writes.is_empty()) {
        let fields = method.writes.iter().map(|(field, _)| field.as_str());
        written.entry(&method.name).or_default().extend(fields);
    }
    // Each round adds a field to a method, so the rounds end.
    let mut grown = !written.is_empty();
    while grown {
        grown = false;
        for method in methods {
            for (callee, _) in &method.calls {
                let Some(fields) = written.get(callee.as_str()).cloned() else {
                    continue;
                };
                let own = written.entry(&method.name).or_default();
                let before = own.len();
                own.extend(fields);
                grown |= own.len() > before;
            }
        }
    }
    let mut found = Vec::new();
    for method in methods {
        let mut push = |field: &str, offset| {
            found.push(HeldFieldWrite {
                class,
                name: field.to_owned(),
                offset,
                until: method.until,
            });
        };
        for (field, offset) in &method.writes {
            push(field, *offset);
        }
        for (callee, offset) in &method.calls {
            for field in written.get(callee.as_str()).into_iter().flatten() {
                push(field, *offset);
            }
        }
    }
    found
}
