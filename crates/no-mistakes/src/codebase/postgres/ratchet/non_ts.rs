use super::{record_queries, Span};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres_analysis::{RatchetSqlSite, SqlGapSites};
use crate::codebase::ts_source::{line_number, relative_slash_path, SourceStore};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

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
            &super::profile_id(profile, false),
        );
    }
    files
        .into_iter()
        .filter(|(_, gaps)| !gaps.is_empty())
        .flat_map(|(path, gaps)| {
            let file = relative_slash_path(root, path);
            let source = sources.read_source_path(path).unwrap_or_default();
            let rust = path.extension().is_some_and(|ext| ext == "rs");
            let reasons = exemptions(&source, rust);
            let literals = postgres.ratchet_python_literals.get(path);
            gaps.into_iter().map(move |(span, site)| RatchetSqlSite {
                file: file.clone(),
                line: site.line,
                analysis_profiles: site.analysis_profiles,
                fingerprint: if site.prefixes.is_empty() {
                    let text = source
                        .get(span.0 as usize..span.1 as usize)
                        .unwrap_or_default();
                    fingerprint_call(text, span.0, rust, literals)
                } else {
                    crate::check_ratchet::fingerprint(site.prefixes)
                },
                unproven: false,
                exemption: reasons.get(&site.line).cloned(),
            })
        })
        .collect()
}

fn fingerprint_call(
    source: &str,
    start: u32,
    rust: bool,
    literals: Option<&BTreeMap<Span, String>>,
) -> String {
    if rust {
        let mut tokens: Vec<_> = rust_tokens(source)
            .filter_map(|(token, span)| {
                use ra_ap_rustc_lexer::TokenKind;
                (!matches!(
                    token,
                    TokenKind::Whitespace
                        | TokenKind::LineComment { .. }
                        | TokenKind::BlockComment { .. }
                ))
                .then_some(slice(source, span))
            })
            .collect();
        trim_rust_call_comma(&mut tokens);
        crate::check_ratchet::fingerprint(tokens)
    } else {
        use ruff_python_ast::token::TokenKind;
        let mut open_parens = Vec::new();
        let mut tokens = Vec::new();
        for (kind, span) in python_tokens(source).filter(|(token, _)| {
            !matches!(
                token,
                TokenKind::Comment | TokenKind::Newline | TokenKind::NonLogicalNewline
            )
        }) {
            if kind == TokenKind::Lpar {
                open_parens.push(tokens.last().is_some_and(|(prev, _)| {
                    matches!(
                        prev,
                        TokenKind::Identifier | TokenKind::Rpar | TokenKind::Rsqb
                    ) || prev.is_soft_keyword()
                }));
            } else if kind == TokenKind::Rpar
                && open_parens.pop() == Some(true)
                && matches!(tokens.last(), Some((TokenKind::Comma, _)))
            {
                tokens.pop();
            }
            tokens.push((kind, span));
        }
        crate::check_ratchet::fingerprint(tokens.into_iter().map(|(_, (left, right))| {
            literals
                .and_then(|literals| literals.get(&(start + left, start + right)))
                .map_or_else(|| slice(source, (left, right)), String::as_str)
        }))
    }
}

fn trim_rust_call_comma(tokens: &mut Vec<&str>) {
    let [.., ",", ")"] = tokens.as_slice() else {
        return;
    };
    let mut depth = 0;
    for (index, token) in tokens.iter().enumerate().rev() {
        match *token {
            ")" => depth += 1,
            "(" => {
                depth -= 1;
                if depth == 0 {
                    if index > 0 && tokens[index - 1] != "!" {
                        tokens.remove(tokens.len() - 2);
                    }
                    return;
                }
            }
            _ => {}
        }
    }
}

fn exemptions(source: &str, rust: bool) -> BTreeMap<usize, String> {
    let comments: Vec<_> = if rust {
        rust_tokens(source)
            .filter_map(|(token, span)| {
                matches!(token, ra_ap_rustc_lexer::TokenKind::LineComment { .. })
                    .then_some((span, 2))
            })
            .collect()
    } else {
        python_tokens(source)
            .filter_map(|(token, span)| {
                matches!(token, ruff_python_ast::token::TokenKind::Comment).then_some((span, 1))
            })
            .collect()
    };
    comments
        .into_iter()
        .filter_map(|((start, end), prefix)| {
            let before = &source[..start as usize];
            let comment = &source[start as usize + prefix..end as usize];
            let line = line_number(source, start);
            let leading = before.rsplit('\n').next()?.trim().is_empty();
            Some((
                line + usize::from(leading),
                super::fingerprint::reason(comment)?.to_owned(),
            ))
        })
        .collect()
}

fn rust_tokens(source: &str) -> impl Iterator<Item = (ra_ap_rustc_lexer::TokenKind, Span)> + '_ {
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

fn python_tokens(
    source: &str,
) -> impl Iterator<Item = (ruff_python_ast::token::TokenKind, Span)> + '_ {
    let mut lexer = ruff_python_parser::lexer::lex(source, ruff_python_parser::Mode::Module);
    std::iter::from_fn(move || {
        let token = lexer.next_token();
        let range = lexer.current_range();
        (token != ruff_python_ast::token::TokenKind::EndOfFile)
            .then_some((token, (range.start().to_u32(), range.end().to_u32())))
    })
}

fn slice(source: &str, (start, end): Span) -> &str {
    &source[start as usize..end as usize]
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "non_ts_tests.rs"]
mod tests;
