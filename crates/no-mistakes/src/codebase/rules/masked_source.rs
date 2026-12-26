use super::RuleFinding;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::{has_disable_file_comment, relative_slash_path, SourceStore};
use std::path::Path;

mod allow;
pub(crate) use allow::FileAllow;

pub(crate) struct MaskedFileContext<'a> {
    pub(crate) root: &'a Path,
    pub(crate) path: &'a Path,
    pub(crate) rule_id: &'a str,
    pub(crate) allow: &'a FileAllow,
    pub(crate) sources: &'a SourceStore,
    pub(crate) defer_suppression: bool,
}

impl<'a> MaskedFileContext<'a> {
    pub(crate) fn new(
        root: &'a Path,
        path: &'a Path,
        rule_id: &'a str,
        allow: &'a FileAllow,
        sources: &'a SourceStore,
        defer_suppression: bool,
    ) -> Self {
        Self {
            root,
            path,
            rule_id,
            allow,
            sources,
            defer_suppression,
        }
    }
}

pub(crate) fn scan_masked_files<T>(
    root: &Path,
    opts: &T,
    files: &[std::path::PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
    check: impl Fn(&Path, &Path, &T, &SourceStore, bool) -> Vec<RuleFinding>,
) -> Vec<RuleFinding> {
    files
        .iter()
        .flat_map(|path| check(root, path, opts, sources, defer_suppression))
        .collect()
}

pub(crate) fn scan_masked_files_checked<T>(
    root: &Path,
    opts: &T,
    files: &[std::path::PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
    check: impl Fn(&Path, &Path, &T, &SourceStore, Option<&AnalysisSession>, bool) -> Vec<RuleFinding>,
) -> Vec<RuleFinding> {
    files
        .iter()
        .flat_map(|path| check(root, path, opts, sources, session, defer_suppression))
        .collect()
}

/// Read, mask, and apply suppression once for file-local Swift/C# scans.
pub(crate) fn scan_masked_file(
    context: MaskedFileContext<'_>,
    mask: fn(&str) -> String,
    detect: impl FnOnce(&str, &str, &str) -> Vec<RuleFinding>,
) -> Vec<RuleFinding> {
    let rel = relative_slash_path(context.root, context.path);
    let Some(source) = super::read_language_source(context.sources, context.path) else {
        return Vec::new();
    };
    scan_masked_loaded(context, &rel, &source, mask, detect)
}

/// Read, mask, and apply suppression once for file-local Swift scans,
/// reporting unreadable selected files through `read_failure`.
pub(crate) fn scan_masked_file_checked(
    context: MaskedFileContext<'_>,
    session: Option<&AnalysisSession>,
    mask: fn(&str) -> String,
    detect: impl FnOnce(&str, &str, &str) -> Vec<RuleFinding>,
) -> Vec<RuleFinding> {
    let rel = relative_slash_path(context.root, context.path);
    let source = match context.sources.read_source_path(context.path) {
        Ok(source) => source,
        Err(error) => {
            if context.allow.suppress(&rel, true) {
                return Vec::new();
            }
            if let Some(session) = session {
                session.record_check_file_analysis_gap(context.rule_id, context.path);
            }
            return vec![super::source_access::read_failure(
                context.root,
                context.path,
                context.rule_id,
                &error,
            )];
        }
    };
    scan_masked_loaded(context, &rel, &source, mask, detect)
}

fn scan_masked_loaded(
    context: MaskedFileContext<'_>,
    rel: &str,
    source: &str,
    mask: fn(&str) -> String,
    detect: impl FnOnce(&str, &str, &str) -> Vec<RuleFinding>,
) -> Vec<RuleFinding> {
    let MaskedFileContext {
        path,
        rule_id,
        allow,
        sources,
        defer_suppression,
        ..
    } = context;
    let code = mask(source);
    let mut findings = detect(source, &code, rel);
    allow.checked(path);
    if allow.suppress(rel, !findings.is_empty())
        || (!defer_suppression && has_disable_file_comment(source, rule_id))
    {
        return Vec::new();
    }
    if !defer_suppression {
        super::suppress_rule_findings_for_path(sources, path, &mut findings);
    }
    findings
}

pub(crate) struct MaskedRuleRequest<'a> {
    pub(crate) root: &'a Path,
    pub(crate) config: &'a crate::config::v2::NoMistakesConfig,
    pub(crate) rule_id: &'a str,
    pub(crate) all_files: &'a [std::path::PathBuf],
    pub(crate) sources: &'a SourceStore,
    pub(crate) session: Option<&'a AnalysisSession>,
    pub(crate) defer_suppression: bool,
}

pub(crate) fn run_masked_diagnostics<T>(
    request: MaskedRuleRequest<'_>,
    is_file: fn(&Path) -> bool,
    compile: impl Fn(
        &Path,
        &crate::config::v2::NoMistakesConfig,
        &crate::config::v2::schema::RuleDef,
        &SourceStore,
    ) -> anyhow::Result<T>,
    allow_of: impl Fn(&T) -> &FileAllow,
    scan: impl Fn(
        &Path,
        &T,
        &[std::path::PathBuf],
        &SourceStore,
        Option<&AnalysisSession>,
        bool,
    ) -> Vec<RuleFinding>,
) -> anyhow::Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    let mut diagnostics = no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics::default();
    for rule in request.config.rule_applications(request.rule_id) {
        let opts = compile(request.root, request.config, rule, request.sources)?;
        let files = super::selected_rule_files_matching_with_sources(
            request.root,
            request.config,
            rule,
            request.all_files,
            request.sources,
            is_file,
        )?;
        let mut findings = scan(
            request.root,
            &opts,
            &files,
            request.sources,
            request.session,
            request.defer_suppression,
        );
        findings.extend(allow_of(&opts).finish(request.root, request.sources));
        diagnostics.append(super::file_diagnostics::application(
            request.root,
            request.sources,
            request.config,
            rule,
            findings,
            request.defer_suppression,
            super::file_diagnostics::InputUncertainty::Read,
        )?);
    }
    Ok(super::file_diagnostics::sorted(diagnostics))
}
