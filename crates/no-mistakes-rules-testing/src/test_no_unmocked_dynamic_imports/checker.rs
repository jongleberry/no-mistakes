use super::{ast, RULE_ID};
use dashmap::DashMap;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct DynamicImportKey {
    pub offset: u32,
    pub file: PathBuf,
    pub line: usize,
    pub specifier: Option<String>,
}

pub struct DynamicImportOutcome {
    pub key: DynamicImportKey,
    pub covered: bool,
    pub findings: Vec<RuleFinding>,
}

pub struct Evaluation<'a> {
    pub root: &'a Path,
    pub file: &'a Path,
    pub mocks: &'a HashSet<PathBuf>,
    pub dependency_cache: &'a DashMap<PathBuf, Arc<Vec<PathBuf>>>,
}

impl Evaluation<'_> {
    pub fn evaluate(
        &self,
        import: ast::DynamicImport,
        resolve: impl FnOnce(&str) -> Option<PathBuf>,
        runtime_deps: impl FnOnce(PathBuf) -> Vec<PathBuf>,
        runtime_deps_excluding_mocks: impl FnOnce(PathBuf) -> Vec<PathBuf>,
    ) -> DynamicImportOutcome {
        let key = DynamicImportKey {
            offset: import.offset,
            file: self.file.to_path_buf(),
            line: import.line,
            specifier: import.specifier.clone(),
        };
        let Some(specifier) = import.specifier else {
            return DynamicImportOutcome {
                key,
                covered: false,
                findings: vec![build_finding(self.root, self.file, import.line, None, None)],
            };
        };
        let Some(target) = resolve(&specifier) else {
            if self.mocks.contains(&PathBuf::from(&specifier)) {
                return DynamicImportOutcome {
                    key,
                    covered: true,
                    findings: Vec::new(),
                };
            }
            return DynamicImportOutcome {
                key,
                covered: false,
                findings: vec![build_finding(
                    self.root,
                    self.file,
                    import.line,
                    Some(specifier),
                    None,
                )],
            };
        };
        if self.mocks.contains(&target) {
            return DynamicImportOutcome {
                key,
                covered: true,
                findings: Vec::new(),
            };
        }
        let deps = if self.mocks.is_empty() {
            self.dependency_cache
                .entry(target.clone())
                .or_insert_with(|| Arc::new(runtime_deps(target.clone())))
                .clone()
        } else {
            Arc::new(runtime_deps_excluding_mocks(target.clone()))
        };
        let mut findings = Vec::new();
        for dependency in std::iter::once(&target).chain(deps.iter()) {
            if !self.mocks.contains(dependency) {
                findings.push(build_finding(
                    self.root,
                    self.file,
                    import.line,
                    Some(specifier.clone()),
                    Some(dependency.clone()),
                ));
            }
        }
        DynamicImportOutcome {
            key,
            covered: false,
            findings,
        }
    }
}

fn build_finding(
    root: &Path,
    file: &Path,
    line: usize,
    specifier: Option<String>,
    target: Option<PathBuf>,
) -> RuleFinding {
    let rel_file = no_mistakes_rule_kernel::paths::relative_slash_path(root, file);
    let rel_target = target
        .as_ref()
        .map(|path| no_mistakes_rule_kernel::paths::relative_slash_path(root, path));
    let label = rel_target
        .as_deref()
        .or(specifier.as_deref())
        .unwrap_or("dynamic import")
        .to_string();
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel_file,
        line,
        import: specifier,
        target: rel_target,
        message: format!("dynamic import dependency `{label}` must be mocked"),
    }
}

#[cfg(test)]
#[path = "checker_tests.rs"]
mod tests;
