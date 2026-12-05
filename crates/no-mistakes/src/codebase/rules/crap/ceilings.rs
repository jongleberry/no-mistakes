use super::RULE_ID;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::baseline::{read_baseline_file, BaselineIndex};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::crap::CompiledCrapOptions;
use std::path::Path;

/// Loads `maxComplexityFile` (baseline format; each `max` is a complexity ceiling).
/// An unusable file leaves the ceilings empty and returns a finding on that file.
pub(super) fn load(
    root: &Path,
    options: &mut CompiledCrapOptions,
    sources: &SourceStore,
) -> Option<RuleFinding> {
    let file = options.max_complexity_file.clone()?;
    match read_baseline_file(root, RULE_ID, &file, sources)
        .and_then(|doc| BaselineIndex::build(RULE_ID, Some(&doc), &[]))
    {
        Ok(index) => {
            options.complexity_ceilings = index;
            None
        }
        Err(error) => Some(RuleFinding {
            rule: RULE_ID.to_owned(),
            file,
            line: 1,
            message: format!("could not use CRAP complexity ceilings: {error:#}"),
            import: None,
            target: Some("invalid-baseline".to_owned()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        }),
    }
}
