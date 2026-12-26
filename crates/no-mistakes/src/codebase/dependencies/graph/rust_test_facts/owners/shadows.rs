use super::{syntax, FxHashMap, FxHashSet, Path};

#[derive(Default)]
pub(super) struct Target<'a> {
    definitions: FxHashSet<&'static str>,
    calls: Vec<(&'a Path, &'static str, usize)>,
}

impl<'a> Target<'a> {
    pub(super) fn record(&mut self, file: &'a Path, source: &syntax::Parsed) {
        // A crate-root extern alias is visible to absolute paths in child modules.
        for name in ["core", "std"] {
            if source
                .bindings
                .iter()
                .any(|b| b.name == name && b.path.import.is_none())
            {
                self.definitions.insert(name);
            }
        }
        for &name in syntax::macros::FORMATTING.iter().chain(&["core", "std"]) {
            if source
                .macro_defs
                .iter()
                .any(|definition| definition == name)
            {
                self.definitions.insert(name);
            }
            if let Some(&line) = source.macro_names.get(name) {
                self.calls.push((file, name, line));
            }
        }
    }

    pub(super) fn finish(
        mut self,
        manifest: Option<&toml::Value>,
        shadowed: &mut FxHashMap<&'a Path, usize>,
    ) {
        if self
            .calls
            .iter()
            .any(|(_, name, _)| matches!(*name, "core" | "std"))
        {
            let deps = manifest.map(super::super::manifests::workspace_deps::dep_entries);
            for name in ["core", "std"] {
                if deps
                    .as_ref()
                    .is_none_or(|deps| deps.iter().any(|(key, _)| *key == name))
                {
                    self.definitions.insert(name);
                }
            }
        }
        for (file, name, line) in self.calls {
            if self.definitions.contains(name) {
                let first = shadowed.entry(file).or_insert(line);
                *first = (*first).min(line);
            }
        }
    }
}
