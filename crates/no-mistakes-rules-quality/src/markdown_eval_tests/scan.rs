use super::{is_eval_test, CompiledOptions, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &impl no_mistakes_rule_kernel::source_access::RuleSources,
) -> Vec<RuleFinding> {
    let mut checked = BTreeSet::new();
    let allowed = opts.allow.iter().collect::<Vec<_>>();
    let usage = no_mistakes_rule_kernel::allow_usage::AllowUsage::new(allowed.len());
    let mut findings = Vec::new();
    for path in files {
        let rel = relative_slash_path(root, path);
        let Some(source) =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, path)
        else {
            continue;
        };
        checked.insert(rel.clone());
        if !is_eval_test(&source, opts) {
            continue;
        }
        if usage.suppress(allowed.iter().map(|allowed| *allowed == &rel)) {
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
    for index in usage.unused() {
        let allowed = allowed[index];
        if !checked.contains(allowed) {
            continue;
        }
        findings.push(RuleFinding { causes: Vec::new(),
            rule: RULE_ID.to_string(),
            file: allowed.clone(),
            line: 1,
            message: format!(
                "stale markdown-eval-tests allowlist entry `{allowed}`: it is not a matching markdown-eval test in this run"
            ),
            import: None,
            target: Some(allowed.clone()), uncovered_lines: Vec::new()
        });
    }
    findings
}
