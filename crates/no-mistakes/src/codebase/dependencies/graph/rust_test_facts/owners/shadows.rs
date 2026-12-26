use super::syntax::macros::{FORMATTING, ROOTS};
use super::{syntax, FxHashMap, FxHashSet, Package, Path};

#[derive(Default)]
pub(super) struct Target<'a> {
    attached: FxHashSet<&'a Path>,
    globs: FxHashSet<&'a Path>,
    definitions: FxHashSet<&'static str>,
    calls: Vec<(&'a Path, &'static str, usize)>,
}

impl<'a> Target<'a> {
    pub(super) fn attach(&mut self, parent: &'a Path, child: &'a Path) {
        self.attached.extend([parent, child]);
    }

    pub(super) fn record(&mut self, file: &'a Path, source: &syntax::Parsed) {
        if !source.globs.is_empty() || source.blocks.iter().any(|block| !block.globs.is_empty()) {
            self.globs.insert(file);
        }
        // Block-local and conditionally relocated module files can import
        // macros through #[macro_use] but are outside the normal module walk.
        if source.unexpanded.written.iter().any(|written| {
            written.within.is_none()
                && matches!(written.target, syntax::unexpanded::Target::Module(_))
        }) {
            self.definitions.extend(FORMATTING);
        }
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
        target: &Path,
        package: Option<&Package>,
        manifest: Option<&toml::Value>,
        shadowed: &mut FxHashMap<&'a Path, usize>,
    ) {
        if self.calls.iter().any(|(_, name, _)| ROOTS.contains(name)) {
            // A glob in an included fragment may bind the Rust 2015 crate root
            // for child modules outside the fragment.
            let legacy_glob =
                !self.globs.is_empty() && package.is_some_and(|p| p.legacy(|| Some(target)));
            let deps = manifest.map(super::super::manifests::workspace_deps::dep_entries);
            for &name in ROOTS {
                if package.is_some_and(|p| p.library_name == name)
                    || legacy_glob
                    || deps
                        .as_ref()
                        .is_none_or(|deps| deps.iter().any(|(key, _)| *key == name))
                {
                    self.definitions.insert(name);
                }
            }
        }
        // An include can splice glob imports into the caller or inherit them.
        // Either direction can hide the expansion, including through nested includes.
        let shared_glob = !self.attached.is_disjoint(&self.globs);
        for (file, name, line) in self.calls {
            if self.definitions.contains(name) || (shared_glob && self.attached.contains(file)) {
                let first = shadowed.entry(file).or_insert(line);
                *first = (*first).min(line);
            }
        }
    }
}
