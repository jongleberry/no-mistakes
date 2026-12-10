use super::{fingerprint, BaselineSite};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::{RuleFinding, SuppressedFinding};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::{resolve, v2::NoMistakesConfig};
use no_mistakes_rule_kernel::suppression::SuppressionDirectiveKind;
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
};
mod merged;
mod native;
pub(super) mod offsets;
mod owners;
pub(super) mod source;
use source::{line_at, without_line_directive};
type FindingKey = (String, String, usize, String);
#[derive(Default)]
pub struct SqlFingerprints(
    BTreeMap<FindingKey, VecDeque<Option<String>>>,
    BTreeMap<FindingKey, Vec<String>>,
);

impl SqlFingerprints {
    pub fn remember(
        &mut self,
        finding: &RuleFinding,
        parts: Option<impl IntoIterator<Item = impl AsRef<str>>>,
    ) {
        self.remember_digest(
            finding,
            parts.map(|parts| fingerprint([fingerprint(parts)])),
        );
    }
    fn remember_digest(&mut self, finding: &RuleFinding, digest: Option<String>) {
        self.0
            .entry((
                finding.rule.clone(),
                finding.file.clone(),
                finding.line,
                finding.message.clone(),
            ))
            .or_default()
            .push_back(digest);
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
        if let Some(digest) = self.0.get_mut(&key).and_then(VecDeque::pop_front).flatten() {
            return Some(digest);
        }
        let locate = crate::codebase::postgres_analysis::hooks().ratchet_sql_line_digest;
        let statement = locate(&resolve(root, Path::new(file)), facts, line, span, offset)?;
        let detail = without_helper_lines(detail(file, Some(line), message));
        Some(fingerprint([statement.as_str(), detail.as_ref()]))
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
            let location = (finding.file.as_str(), finding.line, finding.rule.as_str());
            let (source, span) = line_at(&mut files, sources, root, location);
            let mut site = site(
                &finding.rule,
                file,
                Some(finding.line),
                source,
                &finding.message,
                None,
                sql.take(
                    root,
                    facts,
                    (&finding.rule, &finding.file, finding.line, &finding.message),
                    span,
                    offsets::index(finding),
                ),
            );
            site.analysis_profiles = merged::allow_profiles(config, finding);
            site
        })
        .collect();
    for finding in suppressed.iter().filter(|finding| {
        finding.native_advisory
            || finding.domain == "advisories"
            || config.rule_is_advisory(&finding.rule)
    }) {
        let line = finding.line.map(|line| line.max(1));
        let file = relative_slash_path(root, Path::new(&finding.file));
        let source_path = resolve(root, Path::new(&finding.source_file));
        let track_quotes =
            !no_mistakes_rule_kernel::suppression::markdown_prose(&finding.source_file);
        let reason = sources
            .guarded_regular_path(root, &source_path)
            .and_then(|path| sources.suppressions_for_path(&path))
            .and_then(|index| {
                index.directive_reason(&finding.rule, &finding.directive, track_quotes)
            });
        let (source, sql_digest) = if let Some(line) = line {
            let location = (finding.file.as_str(), line, finding.rule.as_str());
            let (mut source, span) = line_at(&mut files, sources, root, location);
            if finding.directive.kind == SuppressionDirectiveKind::Line
                && finding.directive.line == line
                && finding.source_file == finding.file
            {
                source = without_line_directive(source);
            }
            let digest = sql.take(
                root,
                facts,
                (&finding.rule, &finding.file, line, &finding.reason),
                span,
                None,
            );
            (source, digest)
        } else {
            ("", None)
        };
        sites.push(site(
            &finding.rule,
            file,
            line,
            source,
            &finding.reason,
            reason,
            sql_digest,
        ));
    }
    native::expand_findings(facts, sql.expand_owners(merged::expand(root, facts, sites)))
}
fn site(
    rule: &str,
    file: String,
    line: Option<usize>,
    source: &str,
    message: &str,
    exemption: Option<String>,
    sql: Option<String>,
) -> BaselineSite {
    let detail = without_helper_lines(detail(&file, line, message));
    let source = if rule == crate::codebase::rules::no_empty_or_comments_only_files::RULE_ID {
        ""
    } else {
        source
    };
    let text = source.split_whitespace().collect::<Vec<_>>().join(" ");
    BaselineSite {
        kind: format!("advisory:{rule}"),
        analysis_profiles: Default::default(),
        file,
        line,
        fingerprint: sql.unwrap_or_else(|| fingerprint([text.as_str(), detail.as_ref()])),
        exemption,
        message: Some(message.to_owned()),
    }
}
pub(super) fn detail<'a>(file: &str, line: Option<usize>, message: &'a str) -> &'a str {
    let location = match line {
        Some(line) => format!("{file}:{line}: "),
        None => format!("{file}: "),
    };
    message.strip_prefix(&location).unwrap_or(message)
}
pub(super) fn without_helper_lines(detail: &str) -> std::borrow::Cow<'_, str> {
    const PREFIX: &str = "; helper lines [";
    let Some(start) = detail.find(PREFIX) else {
        return std::borrow::Cow::Borrowed(detail);
    };
    let rest = &detail[start + PREFIX.len()..];
    let Some(end) = rest.find(']') else {
        return std::borrow::Cow::Borrowed(detail);
    };
    if !rest[..end]
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b',' | b' '))
    {
        return std::borrow::Cow::Borrowed(detail);
    }
    std::borrow::Cow::Owned(format!("{}{}", &detail[..start], &rest[end + 1..]))
}
