use super::options::Options;
use super::patterns::{self, CompiledPattern};
use super::RULE_ID;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) fn scan_with_sources(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    // Reject invalid patterns before any source read, including an empty selection.
    let compiled = patterns::compile(&opts.banned_patterns)?;
    let rel_set: HashSet<String> = files
        .iter()
        .map(|path| relative_slash_path(root, path))
        .collect();
    let mut findings = required_findings(root, opts, &rel_set, sources, session);
    if !opts.banned_substrings.is_empty() || !compiled.is_empty() {
        findings.extend(ban_findings(root, opts, &compiled, files, sources, session));
    }
    findings.sort_by(|left, right| {
        left.file
            .cmp(&right.file)
            .then(left.line.cmp(&right.line))
            .then(left.message.cmp(&right.message))
    });
    Ok(findings)
}

fn required_findings(
    root: &Path,
    opts: &Options,
    rel_set: &HashSet<String>,
    sources: &SourceStore,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Vec<RuleFinding> {
    let required: HashSet<&str> = opts
        .required_files
        .iter()
        .map(String::as_str)
        .chain(
            opts.required_substrings
                .iter()
                .map(|spec| spec.file.as_str()),
        )
        .collect();
    required
        .par_iter()
        .flat_map(|req_file| {
            required_file_findings(root, opts, rel_set, sources, session, req_file)
        })
        .collect()
}

fn needs_content(opts: &Options, file: &str) -> bool {
    (opts.required_heading.is_some() && opts.required_files.iter().any(|path| path == file))
        || opts
            .required_substrings
            .iter()
            .any(|spec| spec.file == file)
}

fn required_file_findings(
    root: &Path,
    opts: &Options,
    rel_set: &HashSet<String>,
    sources: &SourceStore,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    req_file: &str,
) -> Vec<RuleFinding> {
    if !rel_set.contains(req_file) {
        return vec![missing_file(req_file)];
    }
    if !needs_content(opts, req_file) {
        return Vec::new();
    }
    let path = crate::config::resolve(root, Path::new(req_file));
    let content = match super::super::source_access::read_selected_source(
        root, &path, RULE_ID, sources, session,
    ) {
        Ok(content) => content,
        Err(finding) => return vec![*finding],
    };
    let mut local = Vec::new();
    if let Some(heading) = opts
        .required_heading
        .as_ref()
        .filter(|_| opts.required_files.iter().any(|file| file == req_file))
    {
        if !crate::codebase::markdown_sections::has_required_heading(&content, heading) {
            local.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: req_file.to_string(),
                line: 1,
                message: format!("{req_file}: missing required heading \"{heading}\""),
                import: None,
                target: Some(format!("required-heading:{heading}")),
            });
        }
    }
    for spec in &opts.required_substrings {
        if spec.file != req_file || content.contains(spec.substring.as_str()) {
            continue;
        }
        local.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: req_file.to_string(),
            line: 1,
            message: format!(
                "{req_file}: missing required substring \"{}\"",
                spec.substring
            ),
            import: None,
            target: Some(format!("required-substring:{}", spec.substring)),
        });
    }
    local
}

fn missing_file(req_file: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: req_file.to_string(),
        line: 1,
        message: "file not found or untracked".to_string(),
        import: None,
        target: None,
    }
}

fn ban_findings(
    root: &Path,
    opts: &Options,
    compiled: &[CompiledPattern],
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Vec<RuleFinding> {
    files
        .par_iter()
        .flat_map(|path| {
            let rel = relative_slash_path(root, path);
            let mut local = Vec::new();
            // The file that declares the ban always contains its text.
            let declares_ban = opts.declared_in.as_deref() == Some(rel.as_str());
            if (declares_ban || opts.banned_substrings.is_empty())
                && !compiled.iter().any(|pattern| pattern.globs.is_match(&rel))
            {
                return local;
            }
            let content = match super::super::source_access::read_selected_source(
                root, path, RULE_ID, sources, session,
            ) {
                Ok(content) => content,
                Err(finding) if !needs_content(opts, &rel) => return vec![*finding],
                Err(_) => return local,
            };
            for banned in opts.banned_substrings.iter().filter(|_| !declares_ban) {
                if let Some(offset) = content.find(banned.as_str()) {
                    let line = crate::codebase::ts_source::byte_offset_to_line(&content, offset);
                    local.push(RuleFinding {
                        causes: Vec::new(),
                        uncovered_lines: Vec::new(),
                        rule: RULE_ID.to_string(),
                        file: rel.clone(),
                        line: 1,
                        message: format!(
                            "{rel}: contains banned substring \"{banned}\" on line {line}"
                        ),
                        import: None,
                        target: Some(format!("banned-substring:{banned}")),
                    });
                }
            }
            if !compiled.is_empty() {
                local.extend(patterns::findings_in_file(&rel, &content, compiled));
            }
            local
        })
        .collect()
}
