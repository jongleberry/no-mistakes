use super::entries;
use super::scan::ParsedConfig;
use anyhow::Result;
use no_mistakes_core::codebase::rules::path_filter::GlobMatcher;
use no_mistakes_core::codebase::ts_source::{
    host_comments_for_path, relative_slash_path, SourceStore,
};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const DIRECTIVE: &str = "ast-grep-ignore";

pub(super) struct SourceScan<'a> {
    pub(super) root: &'a Path,
    pub(super) config: &'a NoMistakesConfig,
    pub(super) rule: &'a RuleDef,
    pub(super) parsed: &'a [ParsedConfig],
    pub(super) broken_projects: &'a BTreeSet<String>,
    pub(super) tracked: &'a [String],
    pub(super) source_include: &'a GlobMatcher,
    pub(super) source_exclude: &'a GlobMatcher,
    pub(super) sources: &'a SourceStore,
}

pub(super) fn scan(ctx: &SourceScan<'_>) -> Result<Vec<RuleFinding>> {
    let mut project_rules: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for item in ctx.parsed {
        let entry = project_rules.entry(item.project.clone()).or_default();
        entry.extend(entries::rule_ids(item.documents.indexed_values()));
    }
    if project_rules.is_empty() && ctx.broken_projects.is_empty() {
        return Ok(Vec::new());
    }
    let candidates: Vec<PathBuf> = ctx
        .tracked
        .iter()
        .filter(|rel| {
            ctx.source_include.is_match(rel)
                && (ctx.source_exclude.is_empty() || !ctx.source_exclude.is_match(rel))
        })
        .map(|rel| no_mistakes_core::config::resolve(ctx.root, Path::new(rel)))
        .collect();
    let allowed = no_mistakes_core::codebase::rules::path_filter::filter_rule_files(
        ctx.root,
        ctx.config,
        ctx.rule,
        &candidates,
    )?;
    let selected: Vec<String> = allowed
        .iter()
        .map(|path| relative_slash_path(ctx.root, path))
        .collect();
    let mut findings: Vec<RuleFinding> = selected
        .par_iter()
        .flat_map(|rel| {
            let Some(project) = owning_project(rel, &project_rules, ctx.broken_projects) else {
                return Vec::new();
            };
            let suppress_unknown = ctx.broken_projects.contains(project);
            let known_ids = project_rules.get(project);
            let source = match ctx
                .sources
                .read_source_path(&no_mistakes_core::config::resolve(ctx.root, Path::new(rel)))
            {
                Ok(source) => source,
                Err(error) => {
                    return vec![super::finding(
                        rel,
                        1,
                        format!("failed to read `{rel}` ({error})."),
                        None,
                    )];
                }
            };
            if !source.contains(DIRECTIVE) {
                return Vec::new();
            }
            scan_comments(rel, &source, known_ids, suppress_unknown)
        })
        .collect();
    findings.sort();
    Ok(findings)
}

fn owning_project<'a>(
    rel: &str,
    project_rules: &'a BTreeMap<String, BTreeSet<String>>,
    broken_projects: &'a BTreeSet<String>,
) -> Option<&'a str> {
    project_rules
        .keys()
        .chain(broken_projects.iter())
        .filter(|project| {
            project.is_empty()
                || rel == project.as_str()
                || rel
                    .strip_prefix(project.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
        })
        .max_by_key(|project| project.len())
        .map(String::as_str)
}

fn scan_comments(
    rel: &str,
    source: &str,
    known_ids: Option<&BTreeSet<String>>,
    suppress_unknown: bool,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for (line, comment) in host_comments_for_path(source, Path::new(rel)) {
        if !comment.contains(DIRECTIVE) {
            continue;
        }
        check_comment_line(
            rel,
            line,
            &comment,
            known_ids,
            suppress_unknown,
            &mut findings,
        );
    }
    findings
}

pub(super) fn check_comment_line(
    rel: &str,
    line: usize,
    comment: &str,
    known_ids: Option<&BTreeSet<String>>,
    suppress_unknown: bool,
    out: &mut Vec<RuleFinding>,
) {
    let mut search_from = 0;
    while let Some(pos) = comment[search_from..].find(DIRECTIVE) {
        let start = search_from + pos;
        let end = start + DIRECTIVE.len();
        search_from = end;
        let line_start = comment[..start].rfind('\n').map_or(0, |n| n + 1);
        let directive_line = line
            + comment[..line_start]
                .bytes()
                .filter(|b| *b == b'\n')
                .count();
        let valid_before = !comment[line_start..start]
            .chars()
            .any(char::is_alphanumeric);
        let after = &comment[end..];
        let valid_after =
            after.is_empty() || after.starts_with(':') || after.starts_with(char::is_whitespace);
        if !valid_before || !valid_after {
            continue;
        }
        let Some(rest) = after.strip_prefix(':') else {
            continue;
        };
        let mut saw_id = false;
        let mut cursor = rest;
        loop {
            cursor = cursor.trim_start();
            let token_end = cursor
                .find(|ch: char| ch == ',' || ch.is_whitespace())
                .unwrap_or(cursor.len());
            let token = &cursor[..token_end];
            if token.is_empty() || token == "--" {
                break;
            }
            saw_id = true;
            if !suppress_unknown && known_ids.is_some_and(|ids| !ids.contains(token)) {
                out.push(super::finding(
                    rel,
                    directive_line,
                    format!(
                        "ast-grep-ignore references unknown rule `{token}`. Remove the stale directive or fix the rule ID."
                    ),
                    Some(token.to_string()),
                ));
            }
            cursor = cursor[token_end..].trim_start();
            let Some(next) = cursor.strip_prefix(',') else {
                break;
            };
            cursor = next;
        }
        if !saw_id {
            out.push(super::finding(
                rel,
                directive_line,
                "ast-grep-ignore directive names no rule ID. Name one or more configured rule IDs or remove the colon.".to_string(),
                Some(DIRECTIVE.to_string()),
            ));
        }
    }
}
