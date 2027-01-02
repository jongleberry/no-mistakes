//! Publish a spliced SQL fragment with fresh placeholder coordinates.
use crate::embedded::placeholders::publish_placeholders_with_positions;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::embedded::walk::resolve::rewrite_origins;
use crate::embedded::EmbeddedSqlVariant;

pub(super) fn variant(joined: RecoveredSql, append_sites: Vec<u32>) -> EmbeddedSqlVariant {
    let invocations = joined.invocations.publish(&joined.sql);
    let sql_source_offsets = rewrite_origins(&joined.sql, &joined.origins, 0, true);
    let (sql_text, recovered_placeholder_positions) =
        publish_placeholders_with_positions(joined.sql);
    EmbeddedSqlVariant {
        invocations,
        sql_text,
        sql_source_offsets: sql_source_offsets.into(),
        line: joined.line,
        sql_source_positions: joined.positions,
        recovered_placeholder_positions,
        append_sites,
        first_append_offset: None,
        lookup_disjoint: false,
        variants_truncated: false,
        poisoned_member: false,
        poisoned_member_position: None,
        closed_domain: false,
        type_annotation: false,
    }
}
