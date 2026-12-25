use super::extract::{self, extract_set_with_sql_cache, ExtractedSet, ExtractionIssue};
use super::extraction_completeness;
use super::FiniteSetInputs;
use super::{comparison, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::{EffectiveRuleAnalysis, Effort};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub struct ScanInput<'a> {
    pub root: &'a Path,
    pub policy: EffectiveRuleAnalysis,
    pub opts: &'a Options,
    pub files: &'a [PathBuf],
    pub target_roots: &'a [PathBuf],
    pub inputs: &'a dyn FiniteSetInputs,
    pub path_files: &'a [PathBuf],
}

pub fn scan(
    input: ScanInput<'_>,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    let ScanInput {
        root,
        policy,
        opts,
        files,
        target_roots,
        inputs,
        path_files,
    } = input;
    let mut output = no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics::default();
    let mut unsupported_sets = BTreeSet::new();
    let mut sets = BTreeMap::new();
    let mut sql_cache = BTreeMap::new();
    for spec in &opts.sets {
        if spec.name.is_empty() {
            continue;
        }
        if policy.effort == Effort::Low && !super::low::supports(&spec.kind) {
            super::low::record_unsupported(root, spec, target_roots, inputs, policy, &mut output)?;
            unsupported_sets.insert(spec.name.as_str());
            continue;
        }
        let extract_files = if spec.kind == extract::PATH_REGEX_CAPTURE {
            path_files
        } else {
            files
        };
        let mut extracted = extract_set_with_sql_cache(
            root,
            spec,
            extract_files,
            target_roots,
            inputs,
            Some(&mut sql_cache),
        )?;
        // A partial declaration proves neither membership nor minimum size,
        // even when the diagnostic is advisory, ignored or suppressed.
        if !extracted.issues.is_empty() && spec.reads_declaration() {
            for issue in extracted.issues {
                output.unanalyzable(policy.unanalyzable, finding(&issue));
            }
            unsupported_sets.insert(spec.name.as_str());
            continue;
        }
        for value in &spec.exclude_values {
            extracted.values.remove(value);
        }
        enforce_min_size(spec, &mut extracted);
        sets.insert(spec.name.clone(), extracted);
    }

    let findings = &mut output.findings;
    for set in sets.values() {
        for issue in &set.issues {
            findings.push(finding(issue));
        }
    }
    let mut incomplete_sets = BTreeSet::new();
    for (name, set) in &sets {
        if extraction_completeness::has_unsuppressed_issues(root, set, inputs) {
            incomplete_sets.insert(name.as_str());
        }
    }
    for comparison in &opts.comparisons {
        // Skipped extraction proves nothing, including after ignore or suppression.
        if unsupported_sets.contains(comparison.left.as_str())
            || unsupported_sets.contains(comparison.right.as_str())
        {
            continue;
        }
        let (Some(left), Some(right)) = (sets.get(&comparison.left), sets.get(&comparison.right))
        else {
            continue;
        };
        // An incomplete extraction cannot answer a set comparison soundly.
        // Suppressed extraction issues are intentionally not incomplete: the
        // static values retained by the extractor can still be compared, and
        // the shared suppression pass will remove the issue itself later.
        if incomplete_sets.contains(comparison.left.as_str())
            || incomplete_sets.contains(comparison.right.as_str())
        {
            continue;
        }
        comparison::compare(left, right, comparison, findings);
    }
    no_mistakes_rule_kernel::finding::sort_by_file_and_message(findings);
    Ok(output)
}

fn enforce_min_size(spec: &super::SetSpec, set: &mut ExtractedSet) {
    if spec.min_size == 0 || set.values.len() >= spec.min_size {
        return;
    }
    set.issues.push(ExtractionIssue {
        file: set.file.clone(),
        line: set.line,
        message: format!(
            "finite set '{}' extracted {} values but minSize is {}",
            spec.name,
            set.values.len(),
            spec.min_size
        ),
        target: None,
    });
}

fn finding(issue: &ExtractionIssue) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: issue.file.clone(),
        line: issue.line,
        message: issue.message.clone(),
        import: None,
        target: issue.target.clone(),
    }
}
