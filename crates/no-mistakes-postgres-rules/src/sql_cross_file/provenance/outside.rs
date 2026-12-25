//! Holes that sit outside an identifier position.
use super::super::SqlCall;
use super::bindings::Bindings;
use super::classify_value;
use super::Provenance;
use crate::sql_cross_file::prepared::Facts;
use crate::sql_cross_file::prepared::Graph;
use no_mistakes_ts_facts::extract::ValueExpression;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn retain(
    graph: &dyn Graph,
    facts: &dyn Facts,
    call: &SqlCall<'_>,
    bindings: &Bindings<'_>,
    holes: &[&ValueExpression],
    out: &mut BTreeSet<Provenance>,
) {
    for hole in holes {
        let mut extra = BTreeSet::new();
        classify_value(graph, facts, &call.file, hole, &mut extra, bindings);
        out.extend(
            extra
                .into_iter()
                .filter(|item| retained(bindings, &call.file, item)),
        );
    }
}

/// Drops from `out` the bind values that `hole` added to it.
pub(super) fn release(
    graph: &dyn Graph,
    facts: &dyn Facts,
    call: &SqlCall<'_>,
    bindings: &Bindings<'_>,
    hole: &ValueExpression,
    out: &mut BTreeSet<Provenance>,
) {
    // `sql.raw(id)` holds a plain parameter and is still not a bind value.
    if !bind_value::bind_expression(bindings, &call.file, hole) {
        return;
    }
    let mut extra = BTreeSet::new();
    classify_value(graph, facts, &call.file, hole, &mut extra, bindings);
    for item in extra
        .iter()
        .filter(|item| !retained(bindings, &call.file, item))
    {
        out.remove(item);
    }
}

/// Plain parameters, their members and locals built from them and from literals
/// are known bind values.
fn retained(bindings: &Bindings<'_>, file: &Path, item: &Provenance) -> bool {
    match item {
        Provenance::Reference {
            name,
            scope,
            offset,
            members,
        } => {
            !bindings.plain_parameter(file, *scope, name)
                && !bind_value::bind_value(bindings, file, *scope, name, *offset, members)
        }
        _ => true,
    }
}

mod bind_value;
#[cfg(test)]
mod harness;
#[cfg(test)]
mod tests;
