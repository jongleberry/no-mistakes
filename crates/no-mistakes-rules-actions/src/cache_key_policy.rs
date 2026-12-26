use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;

mod broad_hash;
mod expand;
mod forbidden;
mod group;
mod judge;
mod local_action;
pub mod options;
mod output;
mod output_syntax;
mod scan;
pub(crate) mod shell_bash;
mod shell_cmd;
mod text;

pub use local_action::local_action_dir;

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_CACHE_KEY_POLICY as RULE_ID;

pub fn hit(file: &str, line: usize, message: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: file.into(),
        line,
        message,
        import: None,
        target: None,
    }
}

/// One file's scan result. `complete` is false when the document could not be
/// fully parsed or aligned, so callers must not treat the file as fully
/// checked for exception staleness even though partial matches still count.
pub struct ScanOutcome {
    pub diagnostics: AnalysisDiagnostics,
    pub complete: bool,
}

pub fn evaluate(
    rel: &str,
    source: &str,
    action: bool,
    options: &options::Options,
    actions: &dyn Fn(&str) -> Option<String>,
    audit: no_mistakes_rule_kernel::allow_usage::AuditContext<'_>,
) -> ScanOutcome {
    let configured: Vec<String> = options
        .caches
        .iter()
        .map(|cache| text::norm_literal_path(&cache.path))
        .chain(
            options
                .forbidden_paths
                .iter()
                .map(|path| text::norm_literal_path(path)),
        )
        .collect();
    let mut finding = match scan::analyze(source, action, &configured) {
        scan::Document::Ignored => {
            return ScanOutcome {
                diagnostics: AnalysisDiagnostics::default(),
                complete: true,
            };
        }
        scan::Document::Invalid { line, detail } => hit(
            rel,
            line,
            format!("Invalid YAML ({detail}); fix the YAML so cache keys can be checked."),
        ),
        scan::Document::Unaligned => hit(
            rel,
            1,
            "Cache steps could not be aligned to block-style source locations. Rewrite anchors, aliases, and unusual flow as ordinary block-style steps so cache keys can be checked.".into(),
        ),
        scan::Document::Jobs(jobs) => {
            return ScanOutcome {
                diagnostics: judge::judge(rel, &jobs, options, actions, audit),
                complete: true,
            };
        }
    };
    finding.message = with_message(audit.message, finding.message);
    ScanOutcome {
        diagnostics: AnalysisDiagnostics {
            findings: vec![finding],
            ..Default::default()
        },
        complete: false,
    }
}

#[cfg(test)]
mod tests;
