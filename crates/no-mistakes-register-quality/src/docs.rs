pub mod doc_consistency;
pub mod required_local_docs;

use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_set::DocsQualityRules;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rule_kernel::validate_options::globs;
use std::path::{Path, PathBuf};

pub(crate) static RULES: DocsQualityRules = DocsQualityRules {
    validate_doc_consistency,
    validate_required_local_docs,
    validate_required_doc_section,
    doc_consistency_explicit_inputs,
    doc_consistency_diagnostics_prepared: doc_consistency::diagnostics_prepared,
    required_local_docs_check: required_local_docs::check,
    required_local_docs_check_with_files: required_local_docs::check_with_files,
    required_doc_section_check: required_local_docs::check_required_doc_section,
    required_doc_section_diagnostics: required_local_docs::diagnostics_with_files_and_sources,
};

fn validate_doc_consistency(rule: &RuleDef) -> Result<()> {
    doc_consistency::options::validate_options(&rule.strict_rule_options()?).map(drop)
}

fn validate_required_local_docs(rule: &RuleDef) -> Result<()> {
    let options: required_local_docs::Options = rule.strict_rule_options()?;
    globs(
        &rule.rule,
        "testExcludePatterns",
        &options.test_exclude_patterns,
        |p| p,
    )
}

fn validate_required_doc_section(rule: &RuleDef) -> Result<()> {
    required_local_docs::doc_section::compile_options(&rule.strict_rule_options()?).map(drop)
}

fn doc_consistency_explicit_inputs(root: &Path, rule: &RuleDef) -> Result<Vec<PathBuf>> {
    let options: doc_consistency::options::Options = rule.try_rule_options()?;
    Ok(options
        .required_substrings
        .iter()
        .map(|spec| {
            no_mistakes_core::codebase::ts_resolver::normalize_path(
                &no_mistakes_core::config::resolve(root, Path::new(&spec.file)),
            )
        })
        .collect())
}
