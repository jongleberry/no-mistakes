//! A local that statements write again can hold any value written to it.
use no_mistakes_ts_facts::extract::{IdentifierWrite, TextOrigin, ValueBinding, ValueExpression};

pub struct Rewritten<'a> {
    pub declared_at: u32,
    /// The initializer and every assigned value, from anywhere in the file, each
    /// with the parts of it that are literals. No order is read, so loops and
    /// closures need no special case.
    pub values: Vec<(&'a ValueExpression, Option<&'a TextOrigin>)>,
}

/// `writes` are those of one name, and `declared` is its first value when no
/// assignment carries it, as for `let { sort } = options`. `None` when no
/// statement assigns the name after its declaration, or when one write records
/// no value, as with `++`, destructuring and `for (name of ...)`.
pub(crate) fn rewritten<'a>(
    writes: &[&'a IdentifierWrite],
    declared: Option<&'a ValueBinding>,
) -> Option<Rewritten<'a>> {
    let writes = || writes.iter().filter(|write| write.members.is_empty());
    let (declared_at, value, origin) = writes()
        .find_map(|write| write.assigned.as_deref()?.initial.as_deref())
        .map(|initial| (initial.declared_at, &initial.value, initial.origin.as_ref()))
        .or_else(|| declared.map(|local| (local.declared_at, &local.value, None)))?;
    let mut values = vec![(value, origin)];
    for write in writes().filter(|write| write.at != declared_at) {
        let assigned = write.assigned.as_deref()?;
        values.push((&assigned.value, assigned.origin.as_ref()));
    }
    Some(Rewritten {
        declared_at,
        values,
    })
}
