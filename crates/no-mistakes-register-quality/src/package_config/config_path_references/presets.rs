use super::{Options, Report, RULE_ID};
use no_mistakes_rules_quality::config_path_references::presets::{
    extract, matches_preset, push_filter, push_missing, workspace_filters,
};
pub mod no_mistakes;
use anyhow::Result;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::path::{Path, PathBuf};

struct ScanContext<'a> {
    root: &'a Path,
    config: &'a NoMistakesConfig,
    rel_files: &'a [String],
    sources: &'a no_mistakes_core::codebase::ts_source::SourceStore,
    report: &'a mut Report,
}

pub(super) fn scan(
    root: &Path,
    config: &NoMistakesConfig,
    opts: &Options,
    config_candidates: &[PathBuf],
    rel_files: &[String],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    report: &mut Report,
) -> Result<()> {
    if opts.presets.is_empty() {
        return Ok(());
    }
    let mut context = ScanContext {
        root,
        config,
        rel_files,
        sources,
        report,
    };
    for path in config_candidates {
        let filename = config_filename(path);
        let rel = no_mistakes_core::codebase::ts_source::relative_slash_path(root, path);
        let matched: Vec<&str> = opts
            .presets
            .iter()
            .map(String::as_str)
            .filter(|preset| matches_preset(preset, &filename, &rel))
            .collect();
        if matched.is_empty() {
            continue;
        }
        scan_file(&mut context, path, &rel, &matched)?;
    }
    Ok(())
}

fn scan_file(
    context: &mut ScanContext<'_>,
    path: &Path,
    rel: &str,
    matched: &[&str],
) -> Result<()> {
    let source = match context.sources.read_source_path(path) {
        Ok(source) => source,
        Err(error) => {
            if !context
                .report
                .unread
                .iter()
                .any(|finding| finding.file == rel)
            {
                context
                    .report
                    .unread
                    .push(no_mistakes_rule_kernel::source_access::read_failure(
                        context.root,
                        path,
                        RULE_ID,
                        &error,
                    ));
            }
            return Ok(());
        }
    };
    let sources = context.sources;
    let key_line = |key: &_| sources.key_line(path, key);
    for extracted in matched
        .iter()
        .filter(|preset| *preset == &"no-mistakes")
        .flat_map(|_| no_mistakes::extract(context.config, path))
    {
        push_missing(
            context.root,
            path,
            rel,
            context.rel_files,
            (&mut context.report.findings, &key_line),
            extracted,
        )?;
    }
    if matched.contains(&"pnpm-workspace-filters") {
        let value = match no_mistakes_core::codebase::structured_value::parse_structured_value(
            path, &source,
        ) {
            Ok(value) => value,
            Err(error) => {
                context.report.findings.push(RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: rel.to_string(),
                    line: 1,
                    message: format!("{rel}: {error}"),
                    import: None,
                    target: None,
                });
                return Ok(());
            }
        };
        for filter in workspace_filters(&value) {
            push_filter(
                context.root,
                path,
                rel,
                context.rel_files,
                (
                    &mut context.report.findings,
                    &mut context.report.unread,
                    &key_line,
                ),
                filter,
            )?;
        }
    }
    let structured: Vec<&str> = matched
        .iter()
        .copied()
        .filter(|preset| *preset != "pnpm-workspace-filters" && *preset != "no-mistakes")
        .collect();
    if structured.is_empty() {
        return Ok(());
    }
    let value =
        match no_mistakes_core::codebase::structured_value::parse_structured_value(path, &source) {
            Ok(value) => value,
            Err(error) => {
                context.report.findings.push(RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: rel.to_string(),
                    line: 1,
                    message: format!("{rel}: {error}"),
                    import: None,
                    target: None,
                });
                return Ok(());
            }
        };
    for preset in structured {
        for extracted in extract(preset, &value) {
            push_missing(
                context.root,
                path,
                rel,
                context.rel_files,
                (&mut context.report.findings, &key_line),
                extracted,
            )?;
        }
    }
    Ok(())
}

fn config_filename(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_string()
}
