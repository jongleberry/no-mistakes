use super::super::{csharp_sql, python_sql, rust_sql, swift_sql, EmbeddedSqlOptions};
use super::errors::record_parse_failure;
use super::PreparedPostgresFacts;
use crate::codebase::postgres_analysis::scans::EmbeddedSqlRuleScan;
use no_mistakes_postgres_engine::{EmbeddedSqlCall, EmbeddedSqlFileFacts};
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

mod rust_lex;

pub(super) type NonTsCallCache = OnceCell<Result<Result<NonTsCalls, String>, Arc<std::io::Error>>>;

pub(super) fn is_non_ts_extension(extension: Option<&str>) -> bool {
    matches!(extension, Some("rs" | "py" | "cs" | "swift"))
}

pub(super) enum NonTsCalls {
    Python(Vec<python_sql::PythonSqlCall>),
    Embedded(Vec<EmbeddedSqlCall>),
}

impl NonTsCalls {
    pub(super) fn select(&self, profile: &EmbeddedSqlOptions) -> Vec<EmbeddedSqlCall> {
        match self {
            Self::Python(calls) => python_sql::select_calls(calls, profile),
            Self::Embedded(calls) => calls
                .iter()
                .filter(|call| {
                    profile.executor_names.contains(&call.callee)
                        && call
                            .unproven_receiver_evidence
                            .as_ref()
                            .is_none_or(|evidence| {
                                evidence.retains_candidate(
                                    &profile.executor_factory_names,
                                    &profile.executor_type_names,
                                )
                            })
                })
                .cloned()
                .collect(),
        }
    }
}

pub(super) struct NonTsInput<'a> {
    pub(super) path: &'a Path,
    pub(super) rel: &'a str,
    pub(super) extension: Option<&'a str>,
    pub(super) source: &'a Result<Arc<str>, Arc<std::io::Error>>,
    pub(super) rust: &'a OnceCell<syn::Result<syn::File>>,
    pub(super) cache: &'a NonTsCallCache,
    pub(super) baseline_ratchet: bool,
}

pub(super) fn prepare_file(
    input: &NonTsInput<'_>,
    profile: &EmbeddedSqlOptions,
    scans: &[EmbeddedSqlRuleScan],
    out: &mut PreparedPostgresFacts,
) -> anyhow::Result<Arc<EmbeddedSqlFileFacts>> {
    let calls = input.cache.get_or_init(|| extract(input, out));
    let (calls, parsed_ok) = match calls.as_ref() {
        Ok(Ok(calls)) => (calls.select(profile), true),
        Ok(Err(error)) => {
            record_parse_failure(out, input.path, input.rel, scans, error.clone());
            (Vec::new(), false)
        }
        Err(error) => return Err(anyhow::anyhow!("{error}")),
    };
    let rust = (parsed_ok && input.extension == Some("rs"))
        .then(|| rust_source(input))
        .flatten();
    let (matched_factory_names, matched_type_names) = matched_receiver_names(&calls, profile);
    let file = EmbeddedSqlFileFacts {
        path: input.path.to_path_buf(),
        call_spans: calls.iter().map(|call| call.execution_range).collect(),
        calls,
        matched_factory_names,
        matched_type_names,
        source_comment_spans: rust
            .as_ref()
            .map(|(spans, _)| spans.clone())
            .unwrap_or_default(),
        rust: rust.map(|(_, facts)| facts),
        ..Default::default()
    };
    if parsed_ok
        && scans
            .iter()
            .any(|scan| scan.includes_ratchet_site(profile, input.path, input.rel))
    {
        out.ratchet_non_ts
            .insert((input.path.to_path_buf(), profile.clone()));
    }
    let stored = out
        .non_ts_embedded
        .entry((input.path.to_path_buf(), profile.clone()))
        .or_insert_with(|| Arc::new(file));
    Ok(Arc::clone(stored))
}

fn matched_receiver_names(
    calls: &[EmbeddedSqlCall],
    profile: &EmbeddedSqlOptions,
) -> (Vec<String>, Vec<String>) {
    let mut factories = BTreeSet::new();
    let mut types = BTreeSet::new();
    for evidence in calls
        .iter()
        .filter_map(|call| call.unproven_receiver_evidence.as_ref())
    {
        factories.extend(
            profile
                .executor_factory_names
                .iter()
                .filter(|name| evidence.factory_names.contains(*name))
                .cloned(),
        );
        types.extend(
            profile
                .executor_type_names
                .iter()
                .filter(|name| evidence.type_names.contains(*name))
                .cloned(),
        );
    }
    (factories.into_iter().collect(), types.into_iter().collect())
}

/// Comment spans and helper call sites. Only the `syn` parse is reused from the Rust SQL
/// extraction; the lexer pass for comments and semicolons runs here.
fn rust_source(
    input: &NonTsInput<'_>,
) -> Option<(
    Vec<(u32, u32)>,
    no_mistakes_postgres_engine::prepared::rust_sql::call_sites::RustSourceFacts,
)> {
    let parsed = input.rust.get()?.as_ref().ok()?;
    let source = input.source.as_ref().ok()?;
    let lexed = rust_lex::lex(source);
    Some((
        lexed.comment_spans,
        rust_lex::facts(parsed, lexed.semicolons),
    ))
}

fn extract(
    input: &NonTsInput<'_>,
    out: &mut PreparedPostgresFacts,
) -> Result<Result<NonTsCalls, String>, Arc<std::io::Error>> {
    let store_tree = |(calls, tree)| {
        if input.baseline_ratchet {
            out.ratchet_trees
                .insert(input.path.to_path_buf(), Arc::new(tree));
        }
        NonTsCalls::Embedded(calls)
    };
    input.source.clone().map(|source| match input.extension {
        Some("py") => python_sql::extract(&source, input.baseline_ratchet)
            .map(|(calls, literals)| {
                if !literals.is_empty() {
                    out.ratchet_python_literals
                        .insert(input.path.to_path_buf(), literals);
                }
                NonTsCalls::Python(calls)
            })
            .map_err(|error| format!("could not analyze Python SQL: {error}")),
        Some("cs") => csharp_sql::extract_with_tree(&source)
            .map(store_tree)
            .map_err(|error| format!("could not analyze C# SQL: {error}")),
        Some("swift") => swift_sql::extract_with_tree(&source)
            .map(store_tree)
            .map_err(|error| format!("could not analyze Swift SQL: {error}")),
        _ => input
            .rust
            .get_or_init(|| syn::parse_file(&source))
            .as_ref()
            .map_err(Clone::clone)
            .and_then(rust_sql::parsed_calls)
            .map(NonTsCalls::Embedded)
            .map_err(|error| format!("could not analyze Rust SQL: {error}")),
    })
}
