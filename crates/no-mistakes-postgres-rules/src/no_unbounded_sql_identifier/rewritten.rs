//! A local that statements write again can hold any value written to it.
use no_mistakes_ts_facts::extract::{TextOrigin, ValueExpression, ValueFlowFacts};

pub struct Rewritten<'a> {
    pub declared_at: u32,
    /// The initializer and every assigned value, from anywhere in the file, each
    /// with the parts of it that are literals. No order is read, so loops and
    /// closures need no special case.
    pub values: Vec<(&'a ValueExpression, Option<&'a TextOrigin>)>,
}

/// `None` when no statement assigns `name` after its declaration, or when one
/// write records no value, as with `+=`, `++`, destructuring and `for (name of
/// ...)`.
pub fn rewritten<'a>(flow: &'a ValueFlowFacts, scope: usize, name: &str) -> Option<Rewritten<'a>> {
    let writes = || {
        flow.identifier_writes.iter().filter(move |write| {
            write.scope == scope && write.name == name && write.members.is_empty()
        })
    };
    // One assignment of the local carries its initializer.
    let initial = writes().find_map(|write| write.assigned.as_deref()?.initial.as_deref())?;
    let mut values = vec![(&initial.value, initial.origin.as_ref())];
    for write in writes().filter(|write| write.at != initial.declared_at) {
        let assigned = write.assigned.as_deref()?;
        values.push((&assigned.value, assigned.origin.as_ref()));
    }
    Some(Rewritten {
        declared_at: initial.declared_at,
        values,
    })
}
