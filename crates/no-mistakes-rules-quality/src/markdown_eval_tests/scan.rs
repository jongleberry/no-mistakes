use super::{is_eval_test, CompiledOptions, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

pub fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &impl no_mistakes_rule_kernel::source_access::RuleSources,
    usage: &no_mistakes_rule_kernel::allow_usage::AllowUsage,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for path in files {
        let rel = relative_slash_path(root, path);
        let Some(source) =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, path)
        else {
            opts.read_failed.store(true, Ordering::Relaxed);
            continue;
        };
        if !is_eval_test(&source, opts) {
            continue;
        }
        if let Some(indices) = opts.allow_indices.get(&rel) {
            for &index in indices {
                usage.mark(index);
            }
            continue;
        }
        findings.push(RuleFinding { causes: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.clone(),
            line: 1,
            message: format!(
                "{rel} reads a markdown file and evals a shell block inside a spawned bash/sh/zsh process. Port content assertions to a spawn-free test, or add this exact relative path to options.allow with a rationale."
            ),
            import: None,
            target: Some(rel), uncovered_lines: Vec::new()
        });
    }

    findings
}
