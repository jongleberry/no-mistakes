use crate::postgres::{EmbeddedSqlCall, EmbeddedSqlKind};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use std::path::Path;

pub(super) fn accepts(
    facts: &CheckFactMap,
    path: &Path,
    call: &EmbeddedSqlCall,
    span: (u32, u32),
) -> bool {
    call.kind == EmbeddedSqlKind::Composed
        && call.variants.is_empty()
        && facts
            .ts
            .get(path)
            .and_then(|file| file.postgres().query_annotation_heads.as_deref())
            .is_some_and(|heads| heads.accepts_trusted_append(span))
}
