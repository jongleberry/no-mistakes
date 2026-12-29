use super::{
    collect_variant, merge_legacy_results, selected, set_legacy_errors, Arc, CheckFactVariant,
    CheckFileFacts, Path, VariantParseModes, VariantRecovery,
};

pub(in crate::codebase::check_facts::file::variants) fn collect_legacy_variants(
    session: &crate::codebase::analysis_session::AnalysisSession,
    path: &Path,
    source: &Arc<str>,
    variants: Vec<(usize, &CheckFactVariant<'_>)>,
    modes: &[VariantParseModes],
    results: &mut [Option<CheckFileFacts>],
) {
    let requested = selected(&variants, modes, |mode| mode.legacy_symbols);
    if requested.is_empty() {
        return;
    }
    let collect = |program: &oxc_ast::ast::Program<'_>, parsed: &str, error: Option<String>| {
        requested
            .iter()
            .map(|(index, variant, mode)| {
                if mode.standard || mode.existing_base {
                    let symbols = Arc::new(
                        crate::codebase::ts_symbols::extract_symbols_from_program(program, parsed),
                    );
                    (*index, None, Some(symbols))
                } else {
                    let facts = collect_variant(
                        (session, path),
                        variant,
                        source,
                        program,
                        parsed,
                        error.clone(),
                        VariantRecovery {
                            symbols: true,
                            fatal_parse_error: false,
                        },
                    );
                    (*index, Some(facts), None)
                }
            })
            .collect::<Vec<_>>()
    };
    match session.with_legacy_symbols_program(path, source, collect) {
        Ok(collected) => merge_legacy_results(results, collected),
        Err(error) => set_legacy_errors(results, requested, path, source, error),
    }
}
