use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_ts_facts::extract::ExtractedImport;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use rayon::prelude::*;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub const RULE_ID: &str = "required-companion-imports";

pub struct CompanionImportSourceCheck {
    pub rel: String,
    pub expected: String,
    pub companions: Arc<Vec<PathBuf>>,
}

pub trait CompanionImportFacts: Sync {
    fn get_production_imports(&self, path: &Path) -> Option<&[ExtractedImport]>;
    fn record_projection(&self);
    fn record_union(&self);
}

pub fn findings(
    checks: &[CompanionImportSourceCheck],
    import_paths: &[PathBuf],
    facts: &impl CompanionImportFacts,
) -> Result<Vec<RuleFinding>> {
    let imports: FxHashMap<&Path, FxHashSet<&str>> = import_paths
        .par_iter()
        .map(|file| {
            let imports = facts.get_production_imports(file).ok_or_else(|| {
                anyhow::anyhow!(
                    "missing prepared companion import facts for {}",
                    file.display()
                )
            })?;
            facts.record_projection();
            Ok((
                file.as_path(),
                imports
                    .iter()
                    .filter(|import| !import.computed)
                    .map(|import| import.specifier.as_str())
                    .collect(),
            ))
        })
        .collect::<Result<_>>()?;
    let mut selections: FxHashMap<usize, FxHashSet<&str>> = FxHashMap::default();
    for check in checks {
        selections
            .entry(std::sync::Arc::as_ptr(&check.companions) as usize)
            .or_insert_with(|| {
                facts.record_union();
                check
                    .companions
                    .iter()
                    .flat_map(|file| {
                        imports
                            .get(file.as_path())
                            .into_iter()
                            .flat_map(|imports| imports.iter().copied())
                    })
                    .collect()
            });
    }
    let mut findings = checks
        .par_iter()
        .filter_map(|check| {
            if selections[&(std::sync::Arc::as_ptr(&check.companions) as usize)]
                .contains(check.expected.as_str())
            {
                return None;
            }
            let message = if check.companions.is_empty() {
                "no companion file found importing"
            } else {
                "companion files do not import"
            };
            Some(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: check.rel.clone(),
                line: 1,
                message: format!("{}: {} {}", check.rel, message, check.expected),
                import: None,
                target: Some(check.expected.clone()),
            })
        })
        .collect::<Vec<_>>();
    no_mistakes_rule_kernel::finding::sort_findings(&mut findings);
    Ok(findings)
}
