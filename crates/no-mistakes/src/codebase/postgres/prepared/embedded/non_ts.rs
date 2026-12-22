use super::super::{csharp_sql, python_sql, rust_sql, swift_sql, EmbeddedSqlOptions};
use super::errors::record_parse_failure;
use super::PreparedPostgresFacts;
use crate::codebase::postgres_analysis::scans::EmbeddedSqlRuleScan;
use no_mistakes_postgres_engine::{EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlSyntaxNames};
use std::cell::OnceCell;
use std::path::Path;
use std::sync::Arc;

mod rust_lex;

pub(super) type NonTsCallCache = OnceCell<Result<Result<NonTsCalls, String>, Arc<std::io::Error>>>;

pub(super) fn is_non_ts_extension(extension: Option<&str>) -> bool {
    matches!(extension, Some("rs" | "py" | "cs" | "swift"))
}

pub(super) enum NonTsCalls {
    Python(Vec<python_sql::PythonSqlCall>),
    Embedded(
        Vec<EmbeddedSqlCall>,
        EmbeddedSqlSyntaxNames,
        Vec<no_mistakes_postgres_engine::RustSqlExecution>,
    ),
}

impl NonTsCalls {
    pub(super) fn select(&self, profile: &EmbeddedSqlOptions) -> Vec<EmbeddedSqlCall> {
        match self {
            Self::Python(calls) => python_sql::select_calls(calls, profile),
            Self::Embedded(calls, _, _) => calls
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

    pub(super) fn syntax_names(&self) -> EmbeddedSqlSyntaxNames {
        match self {
            Self::Python(_) => EmbeddedSqlSyntaxNames::default(),
            Self::Embedded(_, names, _) => names.clone(),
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
    // Executor selection applies to executions exactly as it does to the
    // ordinary calls in `select`. A QueryBuilder execution has no SQLx function
    // name (`callee` is `None`): nothing in `executorNames` could ever name it,
    // so it stays selected for every profile rather than vanishing silently.
    let executions = match calls.as_ref() {
        Ok(Ok(NonTsCalls::Embedded(_, _, executions))) => executions
            .iter()
            .filter(|execution| {
                execution
                    .callee
                    .as_ref()
                    .is_none_or(|callee| profile.executor_names.contains(callee))
            })
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    // A proven unbounded origin never ends as silence: when the composition
    // overflowed or the rendered text does not parse, the execution carries an
    // incomplete reason, recorded here as a could-not-analyze entry with the
    // file and line. Executor filtering above already applied.
    let mut incomplete_seen = std::collections::BTreeSet::new();
    for execution in &executions {
        let Some(reason) = &execution.incomplete else { continue };
        if incomplete_seen.insert((execution.line, reason.clone())) {
            record_parse_failure(
                out,
                input.path,
                input.rel,
                scans,
                format!("line {}: {reason}", execution.line),
            );
        }
    }
    let (calls, parsed_ok, syntax_names) = match calls.as_ref() {
        Ok(Ok(calls)) => (calls.select(profile), true, calls.syntax_names()),
        Ok(Err(error)) => {
            record_parse_failure(out, input.path, input.rel, scans, error.clone());
            (Vec::new(), false, EmbeddedSqlSyntaxNames::default())
        }
        Err(error) => return Err(anyhow::anyhow!("{error}")),
    };
    let rust = (parsed_ok && input.extension == Some("rs"))
        .then(|| rust_source(input))
        .flatten();
    let (matched_factory_names, matched_type_names) = matched_syntax_names(&syntax_names, profile);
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
        rust_sql_executions: executions,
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

fn matched_syntax_names(
    syntax: &EmbeddedSqlSyntaxNames,
    profile: &EmbeddedSqlOptions,
) -> (Vec<String>, Vec<String>) {
    let used =
        |name: &String| syntax.call_targets.contains(name) || syntax.type_names.contains(name);
    let factories = profile
        .executor_factory_names
        .iter()
        .filter(|name| used(name))
        .cloned()
        .collect();
    let types = profile
        .executor_type_names
        .iter()
        .filter(|name| used(name))
        .cloned()
        .collect();
    (factories, types)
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
    let store_tree = |(calls, tree, names): (
        Vec<EmbeddedSqlCall>,
        tree_sitter::Tree,
        EmbeddedSqlSyntaxNames,
    )| {
        if input.baseline_ratchet {
            out.ratchet_trees
                .insert(input.path.to_path_buf(), Arc::new(tree));
        }
        NonTsCalls::Embedded(calls, names, Vec::new())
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
            .and_then(rust_sql::parsed_file)
            .map(|file| {
                NonTsCalls::Embedded(
                    file.calls,
                    EmbeddedSqlSyntaxNames::default(),
                    file.executions,
                )
            })
            .map_err(|error| format!("could not analyze Rust SQL: {error}")),
    })
}
