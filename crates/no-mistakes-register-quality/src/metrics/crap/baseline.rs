use super::RULE_ID;
use anyhow::Result;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rule_kernel::baseline::{read_baseline_with, BaselineEntry, BaselineIndex};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::crap::{parse_crap_baseline_json, CompiledCrapOptions};
use std::path::Path;

pub(super) struct LoadedBaseline {
    pub(super) index: BaselineIndex,
    pub(super) saved_rows: Vec<BaselineEntry>,
    pub(super) problem: Option<RuleFinding>,
}

pub(super) fn load(
    root: &Path,
    sources: &SourceStore,
    rule: &RuleDef,
    options: &mut CompiledCrapOptions,
) -> Result<LoadedBaseline> {
    let mut problem = None;
    let mut saved_rows = Vec::new();
    let index = match options.limits.baseline_file.as_deref() {
        Some(file) => {
            match read_baseline_with(root, RULE_ID, file, sources, parse_crap_baseline_json)
                .and_then(|saved| {
                    let index = BaselineIndex::build(
                        RULE_ID,
                        Some(&saved.file),
                        &options.limits.exceptions,
                    )?;
                    options.complexity_ceilings = saved.ceilings;
                    saved_rows = saved.file.entries;
                    Ok(index)
                }) {
                Ok(baseline) => baseline,
                Err(error) => {
                    problem = Some(RuleFinding {
                        rule: RULE_ID.to_owned(),
                        file: file.to_owned(),
                        line: 1,
                        message: rule
                            .with_message(format!("could not use CRAP baseline: {error:#}")),
                        import: None,
                        target: Some("invalid-baseline".to_owned()),
                        causes: Vec::new(),
                        uncovered_lines: Vec::new(),
                    });
                    BaselineIndex::build(RULE_ID, None, &options.limits.exceptions)?
                }
            }
        }
        None => BaselineIndex::build(RULE_ID, None, &options.limits.exceptions)?,
    };
    Ok(LoadedBaseline {
        index,
        saved_rows,
        problem,
    })
}
