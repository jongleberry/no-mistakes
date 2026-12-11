//! CTE output names become visible according to PostgreSQL definition order.
use super::super::{
    expressions, locations::Locations, PostgresSqlFunctionReference, PostgresSqlName,
};
use crate::erased_visit::VisitErased;
use crate::statements::TableTokenIndex;
use std::collections::BTreeMap;

mod facts;
mod table_arms;
mod visitor;
pub(super) use facts::Signatures;
pub(crate) use facts::{DdlDependencies, DdlFunctionReference};
pub(super) use visitor::collect;

pub(crate) fn schema_dependencies(
    node: &impl VisitErased,
    tokens: &TableTokenIndex,
    columns: Option<&BTreeMap<String, String>>,
) -> DdlDependencies {
    let signatures = columns.map_or(Signatures::View, Signatures::Routine);
    collect(node, tokens, None, signatures)
}
