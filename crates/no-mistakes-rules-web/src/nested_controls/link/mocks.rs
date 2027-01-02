//! Follow runtime imports from a test entry. A mock replaces the target
//! module in that test, so unrelated tests cannot establish its callers.
use super::Link;
use crate::nested_controls::extract::{FileControls, Target};
use no_mistakes_core::codebase::dependencies::{
    extract::ImportKind,
    graph::{vitest_import_calls, ImportTarget, NodeId},
};
use no_mistakes_core::codebase::ts_source::{facts::TsFileFacts, relative_slash_path};
use no_mistakes_core::fx::FxHashSet;
use std::path::Path;

const OPEN: &str =
    "The mock's callers cannot all be traced. Use direct JSX imports and pass a text label.";
const MISSING: &str = "A dependency has no readable facts. Check that its source is available.";

impl Link<'_> {
    pub(in super::super) fn mock_children(
        &self,
        root: &Path,
        source: &str,
        name: &str,
    ) -> Result<(), String> {
        let graph = self.graph.ok_or(OPEN)?;
        if graph
            .dependents_of_node(&NodeId::file(root))
            .is_some_and(|edges| !edges.is_empty())
        {
            return Err("Other files reference this mock module. Keep the replacement local to one test entry.".into());
        }
        let target = graph
            .runtime_import_target(root, source, ImportKind::Dynamic)
            .ok_or(OPEN)?;
        if !matches!(target, ImportTarget::File(_) | ImportTarget::External) {
            return Err(OPEN.into());
        }
        let mut seen = FxHashSet::default();
        let mut pending = vec![root];
        let mut count = 0;
        let mut declaration = false;
        while let Some(path) = pending.pop() {
            if !seen.insert(path) {
                continue;
            }
            let ts = self.readable_dependency(path)?;
            let mut checked = FxHashSet::default();
            for import in &ts.imports {
                if matches!(import.kind, ImportKind::Type | ImportKind::RequireResolve) {
                    continue;
                }
                if import.computed {
                    return Err(OPEN.into());
                }
                let spec = import.specifier.as_str();
                let resolved = graph
                    .runtime_import_target(path, spec, import.kind)
                    .ok_or(OPEN)?;
                match &resolved {
                    ImportTarget::File(file) if resolved != target => {
                        pending.push(*file);
                        continue;
                    }
                    ImportTarget::External if source != spec => continue,
                    ImportTarget::File(_) | ImportTarget::External => {}
                    _ => {
                        let file = relative_slash_path(self.root.ok_or(OPEN)?, path);
                        return Err(format!("Cannot trace the import at {file}:{}. Resolve that dependency to check the mock's callers.", import.line));
                    }
                }
                if path == root
                    && spec == source
                    && import.kind == ImportKind::Dynamic
                    && !declaration
                {
                    declaration = true;
                    continue;
                }
                if import.kind != ImportKind::Static || import.re_export {
                    return Err(OPEN.into());
                }
                if checked.insert(spec) {
                    count += self.safe_uses(path, self.file(path).ok_or(MISSING)?, spec, name)?;
                }
            }
        }
        if !declaration || count == 0 {
            return Err("No direct JSX caller of the replacement could be verified. Render a text label in the mock.".into());
        }
        Ok(())
    }

    // A glob or a Vitest loader can expose a component outside the
    // explicit imports checked by the traversal.
    fn readable_dependency(&self, path: &Path) -> Result<&TsFileFacts, &'static str> {
        let ts = &self.facts.ts.get(path).ok_or(MISSING)?.ts;
        if ts.parse_error.is_some()
            || ts.operational_error.is_some()
            || !self.graph.ok_or(OPEN)?.glob_targets(path).is_empty()
            || !self.unread_globs(path, ts).is_empty()
            || !vitest_import_calls(ts).is_empty()
        {
            return Err(OPEN);
        }
        Ok(ts)
    }

    fn safe_uses(
        &self,
        path: &Path,
        file: &FileControls,
        source: &str,
        name: &str,
    ) -> Result<usize, String> {
        let target = Target::Import(source.into(), name.into());
        if file
            .jsx_reads
            .contains_key(&Target::Import(source.into(), "*".into()))
            || file
                .components
                .values()
                .any(|c| c.forwards.contains(&target))
        {
            return Err(OPEN.into());
        }
        let expected = file
            .jsx_reads
            .get(&target)
            .copied()
            .unwrap_or(Some(0))
            .ok_or(OPEN)?;
        let mut count = 0;
        for usage in file.uses.iter().filter(|u| u.target == target) {
            // The real implementation of a JSX child may itself be mocked.
            // Require the use to be safe without substituting its output.
            if let Some((line, _)) = usage.items.first() {
                let file = relative_slash_path(self.root.ok_or(OPEN)?, path);
                return Err(format!("The caller at {file}:{line} may supply a control. Pass a text label or move that content beside the control."));
            }
            count += 1;
        }
        if count != expected {
            return Err(OPEN.into());
        }
        Ok(count)
    }
}
