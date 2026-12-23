use super::{SourceDisableComments, SourceStore};
use crate::codebase::ts_source::{
    comment_directives, matching_host_directive, project_directive, text_directives,
    DisableDirective, HostDirective,
};
use crate::codebase::{
    analysis_session::AnalysisSession, rules::test_no_duplicate_bodies::RULE_ID,
};
use no_mistakes_rule_kernel::suppression::SuppressionDirective;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn contains_directive(path: &Path, source: &str) -> bool {
    no_mistakes_ts_facts::extract::is_indexable(path)
        && source.contains("no-mistakes-disable-")
        && source.contains(RULE_ID)
}

pub(super) fn read(
    session: &AnalysisSession,
    path: &Path,
    source: &Arc<str>,
) -> Arc<[HostDirective]> {
    session
        .with_recovered_program_status(path, source, |program, text, _, panicked| {
            read_parsed(text, (!panicked).then_some(program))
        })
        .unwrap_or_else(|_| read_parsed(source, None))
}

pub(super) fn read_parsed(
    source: &str,
    program: Option<&oxc_ast::ast::Program<'_>>,
) -> Arc<[HostDirective]> {
    let source = crate::text::normalize_js_line_breaks(source);
    match program {
        Some(program) => comment_directives(&source, program).into(),
        None => {
            let header = header(&source);
            let start = header.len() - header.trim_start_matches('\u{FEFF}').len();
            text_directives(header, start..header.len(), 1, true).collect()
        }
    }
}

fn header(source: &str) -> &str {
    // A fatal parse can discard the comment list. Recover only the header,
    // where neither string literals nor non-JavaScript comment prefixes apply.
    let mut rest = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    if rest.starts_with("#!") {
        rest = after_line(rest);
    }
    loop {
        rest = rest.trim_start();
        if rest.starts_with("//") {
            rest = after_line(rest);
        } else if let Some(block) = rest.strip_prefix("/*") {
            let Some((_, after)) = block.split_once("*/") else {
                break;
            };
            rest = after;
        } else {
            break;
        }
    }
    &source[..source.len() - rest.len()]
}

fn after_line(source: &str) -> &str {
    source.split_once('\n').map_or("", |(_, after)| after)
}

impl SourceStore {
    pub(crate) fn prepare_audit_duplicate_body_suppressions<'a>(
        &self,
        paths: impl IntoIterator<Item = &'a PathBuf>,
        session: Option<&AnalysisSession>,
    ) {
        use rayon::prelude::*;
        let paths: Vec<_> = paths.into_iter().collect();
        let with_directives: Vec<_> = paths
            .into_par_iter()
            .filter(|path| no_mistakes_ts_facts::extract::is_indexable(path))
            .filter_map(|path| {
                let comments = self.suppressions_for_path(path)?;
                comments.has_javascript_directive().then_some(comments)
            })
            .collect();
        // Audit-only sources may still have a cached program on the preparing thread.
        for comments in with_directives {
            comments.javascript(session);
        }
    }
}

impl SourceDisableComments {
    pub(crate) fn has_javascript_directive(&self) -> bool {
        *self
            .has_javascript_directive
            .get_or_init(|| contains_directive(&self.path, &self.source))
    }

    /// The directives that `test-no-duplicate-bodies` reads, by JavaScript line.
    fn javascript(&self, session: Option<&AnalysisSession>) -> Option<&Arc<[HostDirective]>> {
        if let Some(found) = self.javascript.get() {
            return Some(found);
        }
        if !self.has_javascript_directive() {
            return None;
        }
        Some(self.javascript.get_or_init(|| {
            let fallback;
            let session = if let Some(session) = session {
                session
            } else {
                fallback = AnalysisSession::new(self.observer.clone());
                &fallback
            };
            read(session, &self.path, &self.source)
        }))
    }

    pub(super) fn own_directives(&self, rule: &str) -> Option<&Arc<[HostDirective]>> {
        (rule == RULE_ID).then(|| self.javascript(None)).flatten()
    }
}

pub(super) fn matching_own_directive<'a>(
    found: &'a [HostDirective],
    rule: &str,
    line: Option<u32>,
) -> Option<&'a HostDirective> {
    let whole_file = |item: &&HostDirective| {
        item.misplaced.is_none()
            && *item.rule == *rule
            && matches!(item.directive, DisableDirective::File { .. })
    };
    found
        .iter()
        .find(whole_file)
        .or_else(|| matching_host_directive(found, rule, line?))
}

pub(super) fn own_directive_reason(
    found: &[HostDirective],
    rule: &str,
    directive: &SuppressionDirective,
) -> Option<String> {
    found
        .iter()
        .find(|item| {
            item.misplaced.is_none()
                && *item.rule == *rule
                && project_directive(item.directive) == *directive
        })
        .and_then(|item| item.reason.as_deref().map(str::to_owned))
}

impl SourceStore {
    pub(crate) fn read_duplicate_body_directives(
        path: &Path,
        source: &str,
        program: &oxc_ast::ast::Program<'_>,
        panicked: bool,
    ) -> Option<Arc<[HostDirective]>> {
        contains_directive(path, source)
            .then(|| read_parsed(source, (!panicked).then_some(program)))
    }

    pub(crate) fn cache_duplicate_body_directives(
        &self,
        path: &Path,
        found: &Arc<[HostDirective]>,
    ) {
        if let Some(comments) = self.suppressions_for_path(path) {
            comments.javascript.get_or_init(|| Arc::clone(found));
        }
    }

    pub(crate) fn duplicate_body_directives(
        &self,
        path: &Path,
        session: Option<&AnalysisSession>,
    ) -> Option<Arc<[HostDirective]>> {
        let comments = self.suppressions_for_path(path)?;
        comments.javascript(session).map(Arc::clone)
    }
}
