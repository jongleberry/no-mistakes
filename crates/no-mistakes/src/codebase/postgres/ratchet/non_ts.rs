use super::{record_queries, Span};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres_analysis::{RatchetSqlSite, SqlGapSites};
use crate::codebase::ts_source::{line_number, relative_slash_path, SourceStore};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

mod python;
mod rust;
mod tree_sitter_lang;

#[derive(Clone, Copy)]
enum NonTsLanguage {
    Rust,
    Python,
    CSharp,
    Swift,
}

impl NonTsLanguage {
    fn from_path(path: &Path) -> Self {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("rs") => Self::Rust,
            Some("cs") => Self::CSharp,
            Some("swift") => Self::Swift,
            _ => Self::Python,
        }
    }
}

pub(super) fn collect(
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> Vec<RatchetSqlSite> {
    let postgres = facts.postgres();
    let mut files = BTreeMap::<_, SqlGapSites>::new();
    for key @ (path, profile) in &postgres.ratchet_non_ts {
        let embedded = &postgres.non_ts_embedded[key];
        let statements = facts
            .postgres_statements(path, Some(profile))
            .unwrap_or_default();
        record_queries(
            embedded,
            statements,
            &mut BTreeSet::new(),
            files.entry(path).or_default(),
            (&super::profile_id(profile, false), true),
        );
    }
    files
        .into_iter()
        .filter(|(_, gaps)| !gaps.is_empty())
        .flat_map(|(path, gaps)| {
            let file = relative_slash_path(root, path);
            let source = sources.read_source_path(path).unwrap_or_default();
            let language = NonTsLanguage::from_path(path);
            let reasons = exemptions(&source, language);
            let literals = postgres.ratchet_python_literals.get(path);
            gaps.into_iter().map(move |(span, site)| RatchetSqlSite {
                file: file.clone(),
                line: site.line,
                analysis_profiles: site.analysis_profiles,
                fingerprint: if site.prefixes.is_empty() {
                    let text = source
                        .get(span.0 as usize..span.1 as usize)
                        .unwrap_or_default();
                    fingerprint_call(text, span.0, language, literals)
                } else {
                    crate::check_ratchet::fingerprint(site.prefixes)
                },
                unproven: false,
                uncertain: false,
                exemption: reasons.get(&site.line).cloned(),
            })
        })
        .collect()
}

fn fingerprint_call(
    source: &str,
    start: u32,
    language: NonTsLanguage,
    literals: Option<&BTreeMap<Span, String>>,
) -> String {
    match language {
        NonTsLanguage::Rust => rust::fingerprint_call(source),
        NonTsLanguage::Python => python::fingerprint_call(source, start, literals),
        NonTsLanguage::CSharp => {
            tree_sitter_lang::fingerprint_call(source, tree_sitter_c_sharp::LANGUAGE.into())
        }
        NonTsLanguage::Swift => {
            tree_sitter_lang::fingerprint_call(source, tree_sitter_swift::LANGUAGE.into())
        }
    }
}

fn exemptions(source: &str, language: NonTsLanguage) -> BTreeMap<usize, String> {
    let comments: Vec<_> = match language {
        NonTsLanguage::Rust => rust_tokens(source)
            .filter_map(|(token, span)| {
                matches!(token, ra_ap_rustc_lexer::TokenKind::LineComment { .. })
                    .then_some((span, 2))
            })
            .collect(),
        NonTsLanguage::Python => python::tokens(source)
            .filter_map(|(token, span)| {
                matches!(token, ruff_python_ast::token::TokenKind::Comment).then_some((span, 1))
            })
            .collect(),
        NonTsLanguage::CSharp => {
            tree_sitter_lang::line_comments(source, tree_sitter_c_sharp::LANGUAGE.into())
        }
        NonTsLanguage::Swift => {
            tree_sitter_lang::line_comments(source, tree_sitter_swift::LANGUAGE.into())
        }
    };
    comments
        .into_iter()
        .filter_map(|((start, end), prefix)| {
            let before = &source[..start as usize];
            let comment = &source[start as usize + prefix..end as usize];
            let line = line_number(source, start);
            let leading = before.rsplit('\n').next().unwrap_or("").trim().is_empty();
            Some((
                line + usize::from(leading),
                super::fingerprint::reason(comment)?.to_owned(),
            ))
        })
        .collect()
}

pub(super) fn rust_tokens(
    source: &str,
) -> impl Iterator<Item = (ra_ap_rustc_lexer::TokenKind, Span)> + '_ {
    ra_ap_rustc_lexer::tokenize(source, ra_ap_rustc_lexer::FrontmatterAllowed::No).scan(
        0,
        |start, token| {
            let end = *start + token.len;
            let span = (*start, end);
            *start = end;
            Some((token.kind, span))
        },
    )
}

pub(super) fn slice(source: &str, (start, end): Span) -> &str {
    &source[start as usize..end as usize]
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "non_ts_tests.rs"]
mod tests;
