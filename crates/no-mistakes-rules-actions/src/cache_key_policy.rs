use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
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
mod shell_bash;
mod shell_cmd;
mod text;

pub use local_action::local_action_dir;

pub const RULE_ID: &str = "github-actions-cache-key-policy";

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

pub fn evaluate(
    rel: &str,
    source: &str,
    action: bool,
    options: &options::Options,
    rule_message: Option<&str>,
    unanalyzable: Unanalyzable,
    actions: &dyn Fn(&str) -> Option<String>,
) -> AnalysisDiagnostics {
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
    let finding = match scan::analyze(source, action, &configured) {
        scan::Document::Ignored => return AnalysisDiagnostics::default(),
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
            return judge::judge(
                rel,
                &jobs,
                options,
                rule_message,
                actions,
                unanalyzable,
            );
        }
    };
    AnalysisDiagnostics {
        findings: vec![finding],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests;
