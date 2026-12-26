use super::syntax::macros::{FORMATTING, ROOTS};
use super::{syntax, FxHashMap, FxHashSet, Path};

#[derive(Default)]
pub(super) struct Target<'a> {
    definitions: FxHashSet<&'static str>,
    calls: Vec<(&'a Path, &'static str, usize)>,
}

impl<'a> Target<'a> {
    pub(super) fn record(&mut self, file: &'a Path, source: &syntax::Parsed) {
        // Absolute paths in Rust 2015 can resolve through a module or import
        // in another file. Included fragments can also share lexical bindings.
        for candidate in syntax::macros::possible_shadows(source) {
            if let Some(&name) = FORMATTING
                .iter()
                .chain(ROOTS)
                .find(|&&name| candidate == name)
            {
                self.definitions.insert(name);
            }
        }
        for &name in FORMATTING.iter().chain(ROOTS) {
            if let Some(&line) = source.macro_names.get(name) {
                self.calls.push((file, name, line));
            }
        }
    }

    pub(super) fn finish(
        mut self,
        manifest: Option<&toml::Value>,
        legacy_glob: bool,
        shadowed: &mut FxHashMap<&'a Path, usize>,
    ) {
        if self.calls.iter().any(|(_, name, _)| ROOTS.contains(name)) {
            let deps = manifest.map(super::super::manifests::workspace_deps::dep_entries);
            for &name in ROOTS {
                if legacy_glob
                    || deps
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
