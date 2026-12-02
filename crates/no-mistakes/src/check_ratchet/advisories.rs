use super::{fingerprint, BaselineSite};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::{RuleFinding, SuppressedFinding};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
    sync::Arc,
};

#[derive(Default)]
pub struct SqlFingerprints(BTreeMap<(String, String, usize, String), VecDeque<String>>);

impl SqlFingerprints {
    pub fn remember(
        &mut self,
        finding: &RuleFinding,
        parts: impl IntoIterator<Item = impl AsRef<str>>,
    ) {
        self.0
            .entry((
                finding.rule.clone(),
                finding.file.clone(),
                finding.line,
                finding.message.clone(),
            ))
            .or_default()
            .push_back(fingerprint([fingerprint(parts)]));
    }

    fn take(
        &mut self,
        root: &Path,
        facts: &CheckFactMap,
        (rule, file, line, message): (&str, &str, usize, &str),
        span: Option<(u32, u32)>,
        offset: Option<usize>,
    ) -> Option<String> {
        if !rule.starts_with("postgres-") {
            return None;
        }
        let key = (rule.into(), file.into(), line, message.into());
        if let Some(digest) = self.0.get_mut(&key).and_then(VecDeque::pop_front) {
            return Some(digest);
        }
        let locate = crate::codebase::postgres_analysis::hooks().ratchet_sql_line_digest;
        let statement = locate(&root.join(file), facts, line, span, offset)?;
        Some(fingerprint([
            statement.as_str(),
            detail(file, line, message),
        ]))
    }
}

pub fn sites(
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    config: &NoMistakesConfig,
    advisories: &[RuleFinding],
    suppressed: &[SuppressedFinding],
    sql: &mut SqlFingerprints,
) -> Vec<BaselineSite> {
    let mut files = BTreeMap::new();
    let mut sites: Vec<_> = advisories
        .iter()
        .map(|finding| {
            let file = relative_slash_path(root, Path::new(&finding.file));
            let (source, span) = line_at(&mut files, sources, root, &file, finding.line);
            site(
                &finding.rule,
                file,
                finding.line,
                source,
                &finding.message,
                None,
                sql.take(
                    root,
                    facts,
                    (&finding.rule, &finding.file, finding.line, &finding.message),
                    span,
                    offset_index(finding),
                ),
            )
        })
        .collect();
    for finding in suppressed
        .iter()
        .filter(|finding| finding.domain == "advisories" || config.rule_is_advisory(&finding.rule))
    {
        let line = finding.line.unwrap_or(1).max(1);
        let file = relative_slash_path(root, Path::new(&finding.file));
        let (directive, _) = line_at(
            &mut files,
            sources,
            root,
            &finding.source_file,
            finding.directive.line,
        );
        let reason = directive
            .split_once(&format!(" {}:", finding.rule))
            .map(|(_, reason)| reason.trim())
            .filter(|reason| !reason.is_empty())
            .map(str::to_owned);
        let (source, span) = line_at(&mut files, sources, root, &file, line);
        sites.push(site(
            &finding.rule,
            file,
            line,
            source,
            &finding.reason,
            reason,
            sql.take(
                root,
                facts,
                (&finding.rule, &finding.file, line, &finding.reason),
                span,
                None,
            ),
        ));
    }
    sites
}

fn offset_index(finding: &RuleFinding) -> Option<usize> {
    if finding.rule != "postgres-no-offset" {
        return None;
    }
    match finding.target.as_deref()? {
        "offset" => Some(0),
        target => target
            .strip_prefix("offset#")
            .and_then(|ordinal| ordinal.parse::<usize>().ok())?
            .checked_sub(1),
    }
}

fn site(
    rule: &str,
    file: String,
    line: usize,
    source: &str,
    message: &str,
    exemption: Option<String>,
    sql: Option<String>,
) -> BaselineSite {
    let detail = detail(&file, line, message);
    let source = source
        .split_once("no-mistakes-disable-line")
        .map_or(source, |(source, _)| source);
    let text = source.split_whitespace().collect::<Vec<_>>().join(" ");
    BaselineSite {
        kind: format!("advisory:{rule}"),
        file,
        line,
        fingerprint: sql.unwrap_or_else(|| fingerprint([text.as_str(), detail])),
        exemption,
        message: Some(message.to_owned()),
    }
}

fn detail<'a>(file: &str, line: usize, message: &'a str) -> &'a str {
    let location = format!("{file}:{line}: ");
    message.strip_prefix(&location).unwrap_or(message)
}

#[derive(Default)]
struct Lines {
    source: Arc<str>,
    starts: Vec<usize>,
}

fn line_at<'a>(
    files: &'a mut BTreeMap<String, Lines>,
    sources: &SourceStore,
    root: &Path,
    file: &str,
    line: usize,
) -> (&'a str, Option<(u32, u32)>) {
    let file = files.entry(file.to_owned()).or_insert_with(|| {
        let Ok(source) = sources.read_source_path(&root.join(file)) else {
            return Lines::default();
        };
        let starts = std::iter::once(0)
            .chain(memchr::memchr_iter(b'\n', source.as_bytes()).map(|offset| offset + 1))
            .collect();
        Lines { source, starts }
    });
    let Some(start) = line.checked_sub(1).and_then(|index| file.starts.get(index)) else {
        return ("", None);
    };
    let end = file.starts.get(line).copied().unwrap_or(file.source.len());
    (
        file.source[*start..end].trim(),
        Some((*start as u32, end as u32)),
    )
}
