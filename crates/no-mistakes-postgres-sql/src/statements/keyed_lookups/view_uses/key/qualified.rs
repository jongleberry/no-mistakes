use super::{KeyConditions, KeyTarget};
use crate::idents::{ident_key, relation_suffix_key};
use crate::statement_facts::{SqlSchemaQualifiedViewRead, SqlViewKeyCondition};
use crate::statements::keyed_lookups::table::column_reference;
use sqlparser::ast::Ident;

pub(super) fn qualified_id(
    parts: &[Ident],
    target: &KeyTarget<'_>,
    conditions: &mut KeyConditions,
) -> bool {
    column_reference(parts).is_some_and(|(column, qualifier)| {
        if ident_key(column) != "id" {
            return false;
        }
        if target.qualifiers.contains(&qualifier.as_str()) {
            return true;
        }
        let short = relation_suffix_key(&qualifier);
        if qualifier == short
            || target.unaliased.as_ref().is_none_or(|target| {
                target.name != short || (target.has_local_qualified_peer)(&qualifier)
            })
        {
            return false;
        }
        conditions
            .dependencies
            .push(vec![SqlViewKeyCondition::Schema(
                SqlSchemaQualifiedViewRead {
                    relation: qualifier,
                    matches_default_schema: false,
                },
            )]);
        true
    })
}
