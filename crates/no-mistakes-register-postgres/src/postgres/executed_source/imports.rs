use super::{EmbeddedSqlOptions, ExecutedPostgresSource};
use crate::postgres::extract_embedded_sql_from_program;
use crate::CheckFileFactsPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::ts_source::facts::{
    collect_file_facts_from_program, TsFactContext, TsFactPlan,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn extract_source_with_imports(
    source: &ExecutedPostgresSource,
    options: &EmbeddedSqlOptions,
    session: &AnalysisSession,
) -> Result<(PathBuf, CheckFileFacts)> {
    let path = Path::new(&source.file_name);
    session.with_program(
        path,
        &Arc::from(source.source.as_str()),
        |program, source_text| {
            let embedded = extract_embedded_sql_from_program(path, program, source_text, options);
            let mut annotation =
                super::super::query_annotation::collect(program, source_text, options);
            annotation.precise_records = true;
            let ts = collect_file_facts_from_program(
                path,
                TsFactPlan::imports(),
                &TsFactContext::default(),
                source_text,
                program,
                None,
                None,
            );
            let mut file = CheckFileFacts::default();
            file.ts = Arc::new(ts);
            file.postgres_file = crate::postgres::check_analysis::file::PostgresFileFacts {
                embedded_sql: vec![(Arc::new(options.clone()), embedded.into())],
                query_annotation: vec![(options.clone(), annotation)],
                ..Default::default()
            }
            .into_payload();
            (path.to_path_buf(), file)
        },
    )
}

// Source extraction has exactly one executor profile. Resolve against the
// supplied modules before projection consumes any file's pending facts.
pub(super) fn project_choices(
    entries: &mut [(PathBuf, CheckFileFacts)],
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) {
    use no_mistakes_core::codebase::ts_resolver::normalize_path;
    let mut decisions = Vec::new();
    let modules = std::cell::OnceCell::new();
    for (index, (path, file)) in entries.iter().enumerate() {
        let pending = &file.postgres().embedded_sql[0].1.pending_relative.typed;
        for (seq, request) in &pending.requests {
            if !pending.choices.contains_key(seq) {
                continue;
            }
            let catalog = modules.get_or_init(|| {
                entries
                    .iter()
                    .map(|(path, file)| {
                        (
                            normalize_path(path),
                            &file.postgres().embedded_sql[0]
                                .1
                                .pending_relative
                                .typed
                                .module,
                        )
                    })
                    .collect::<no_mistakes_core::fx::FxHashMap<_, _>>()
            });
            let missing = std::cell::Cell::new(false);
            let proofs = request.prove_each(
                &normalize_path(path),
                &pending.module,
                &|specifier, _, from| {
                    let target = resolve(specifier, from);
                    if target.is_none() {
                        missing.set(true);
                    }
                    target.map(|path| (path, false))
                },
                &|path| catalog.get(path).map(|module| module.as_ref().clone()),
            );
            let result = proofs
                .iter()
                .find_map(|proof| proof.as_ref().err().cloned())
                .map_or(Ok(()), Err);
            let flags = proofs.iter().map(|proof| proof.is_ok()).collect();
            decisions.push((index, *seq, flags, result.is_ok() && !missing.get()));
        }
    }
    for (index, seq, flags, proven) in decisions {
        let typed = &mut entries[index]
            .1
            .postgres_mut()
            .embedded_mut(0)
            .pending_relative
            .typed;
        typed.read_proofs.insert(seq, flags);
        if proven {
            typed.proven.insert(seq);
        }
    }
    for (_, file) in entries.iter_mut() {
        let facts = file.postgres_mut().embedded_mut(0);
        if !facts.pending_relative.typed.proven.is_empty() {
            super::super::project_relative_scoped_facts(facts, None, |_| None);
        }
    }
}
