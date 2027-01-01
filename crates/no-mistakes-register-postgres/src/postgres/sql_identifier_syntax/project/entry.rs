use super::{collect_prepared, EmbeddedSqlOptions, FileFacts, Program, TsFileFacts};
pub(super) type Declared = std::collections::BTreeMap<
    EmbeddedSqlOptions,
    Vec<no_mistakes_core::config::v2::schema::EffectTargetConfig>,
>;
pub(crate) fn collect_with_scopes(
    program: &Program<'_>,
    ts: &TsFileFacts,
    source: &str,
    profiles: &[EmbeddedSqlOptions],
    declared: (&Declared, &Declared),
    scopes: &mut crate::postgres::embedded::scoped_bindings::PreparedScopes,
    baseline_ratchet: bool,
) -> FileFacts {
    collect_prepared(
        program,
        ts,
        source,
        profiles,
        declared,
        scopes,
        baseline_ratchet,
    )
}
