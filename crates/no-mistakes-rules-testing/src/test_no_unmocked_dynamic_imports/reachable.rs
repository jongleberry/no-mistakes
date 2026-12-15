use super::ast;
use anyhow::Result;
use dashmap::DashMap;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Arc,
};

/// The host supplies graph closures and borrows prepared facts for each dependency.
pub trait Host {
    type Report;
    fn dependencies(&self, file: &Path, mocks: &HashSet<PathBuf>) -> Vec<PathBuf>;
    fn selected(&self, file: &Path) -> bool;
    fn with_imports(
        &self,
        file: &Path,
        visit: impl FnOnce(&str, &[ast::DynamicImport]),
    ) -> Result<()>;
    fn disabled(&self, source: &str, line: Option<u32>) -> bool;
    fn evaluate(&self, file: &Path, import: ast::DynamicImport, result: &mut Self::Report);
}
pub fn collect<H: Host>(
    host: &H,
    mut result: H::Report,
    test_file: &Path,
    mocks: &HashSet<PathBuf>,
    dependency_cache: &DashMap<PathBuf, Arc<Vec<PathBuf>>>,
    defer_suppression: bool,
) -> Result<H::Report> {
    // A mock factory replaces this file's body. The graph cut must happen
    // during traversal, before descendants enter a cached closure. Closures
    // with per-test mocks are deliberately not shared by a path-only cache.
    let test_reachable = if mocks.is_empty() {
        dependency_cache
            .entry(test_file.to_path_buf())
            .or_insert_with(|| Arc::new(host.dependencies(test_file, mocks)))
            .clone()
    } else {
        Arc::new(host.dependencies(test_file, mocks))
    };
    for file in test_reachable.iter() {
        if !host.selected(file) || mocks.contains(file) {
            continue;
        }
        host.with_imports(file, |source, imports| {
            if !defer_suppression && host.disabled(source, None) {
                return;
            }
            for import in imports {
                if defer_suppression || !host.disabled(source, Some(import.line as u32)) {
                    host.evaluate(file, import.clone(), &mut result);
                }
            }
        })?;
    }
    Ok(result)
}
