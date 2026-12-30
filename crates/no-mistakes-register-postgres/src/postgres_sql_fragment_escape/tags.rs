use no_mistakes_core::codebase::dependencies::extract::{
    ImportKind, ImportedBinding, ValueBinding,
};
use no_mistakes_core::codebase::postgres::embedded::TrustedSqlTag;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_postgres_rules::sql_fragment_escape::tags::{self, TagFacts};
pub(super) use tags::{exported_name, module_matches};

fn facts(ts: &TsFileFacts) -> TagFacts<'_> {
    TagFacts {
        imported_bindings: &ts.imported_bindings,
        value_flow: &ts.value_flow,
    }
}

pub(super) fn is_fragment_binding(
    ts: &TsFileFacts,
    tags: &[TrustedSqlTag],
    binding: &ValueBinding,
) -> bool {
    tags::is_fragment_binding(facts(ts), tags, binding)
}

pub(super) fn has_tagged_query(ts: &TsFileFacts, tags: &[TrustedSqlTag]) -> bool {
    tags::has_tagged_query(facts(ts), tags)
}

pub(super) fn imported_with_kind<'a>(
    ts: &'a TsFileFacts,
    local: &str,
) -> Option<(&'a ImportedBinding, ImportKind)> {
    tags::imported_with_kind(facts(ts), local)
}

pub(super) fn imported_bindings_with_kind(
    ts: &TsFileFacts,
) -> impl Iterator<Item = (&ImportedBinding, ImportKind)> {
    tags::imported_bindings_with_kind(facts(ts))
}

pub(super) fn binding_is_tag(ts: &TsFileFacts, tags: &[TrustedSqlTag], local: &str) -> bool {
    tags::binding_is_tag(facts(ts), tags, local)
}
