//! A parent glob can only expose names available in the compiling target.
//! Reject the proof for every caller if even one attachment is ambiguous.
use super::super::manifests::workspace_deps::dep_entries;
use super::syntax::macros::origins::{ASSERTIONS, ERRORS};
use super::{syntax, FxHashMap, Package, Path, TargetOwners};

#[derive(Default)]
pub(super) struct Target<'a> {
    feature_checks: Vec<(&'a Path, usize)>,
    assertions: Vec<(&'a Path, usize)>,
    errors: Vec<(&'a Path, usize)>,
    assertion_shadow: bool,
    error_shadow: bool,
    external_glob: bool,
    includes: bool,
    glob: bool,
    incomplete: bool,
}

impl<'a> Target<'a> {
    pub(super) fn missing(&mut self) {
        self.incomplete = true;
    }

    pub(super) fn record(&mut self, file: &'a Path, source: &syntax::Parsed) {
        let calls = &source.origins;
        if let Some(&line) = source.macro_names.get("cfg") {
            self.feature_checks.push((file, line));
        }
        if let Some(line) = calls.assertions {
            self.assertions.push((file, line));
        }
        if let Some(line) = calls.errors {
            self.errors.push((file, line));
            self.error_shadow |= calls.bare.iter().any(|n| !calls.imports.contains(n));
        }
        self.includes |= !source.includes.is_empty();
        self.incomplete |= source.opaque_item
            || source.unjudgeable_include
            || source.unexpanded.written.iter().any(|written| {
                written.within.is_none()
                    && matches!(written.target, syntax::unexpanded::Target::Module(_))
            });
        let blocks = &source.blocks;
        for glob in source
            .globs
            .iter()
            .chain(blocks.iter().flat_map(|b| &b.globs))
        {
            // A glob in a separate module cannot change a modern extern path.
            self.glob = true;
            self.external_glob |= glob.path.segments != ["super"];
        }
        for name in &source.macro_defs {
            self.assertion_shadow |= ASSERTIONS.contains(&name.as_str());
            self.error_shadow |= ERRORS.contains(&name.as_str());
        }
        for binding in source
            .bindings
            .iter()
            .chain(blocks.iter().flat_map(|b| &b.bindings))
        {
            let name = binding.name.as_str();
            self.assertion_shadow |= ASSERTIONS.contains(&name);
            self.error_shadow |= ERRORS.contains(&name)
                && (binding.path.segments != ["anyhow", name] || binding.path.block.is_some());
        }
        self.error_shadow |= source
            .decls
            .iter()
            .chain(blocks.iter().flat_map(|b| &b.decls))
            .any(|d| d.name == "anyhow");
    }

    pub(super) fn finish(
        self,
        target: &Path,
        package: Option<&Package>,
        manifest: Option<&toml::Value>,
        overrides: bool,
        shadowed: &mut FxHashMap<&'a Path, usize>,
    ) {
        // Even a closed file can inherit a macro when compiled as a child.
        for (file, line) in self.feature_checks {
            if file != target || self.incomplete || self.glob || self.includes {
                reject(shadowed, file, line);
            }
        }
        let uncertain = self.incomplete || self.external_glob;
        if uncertain || self.assertion_shadow {
            for (file, line) in self.assertions {
                reject(shadowed, file, line);
            }
        }
        if !self.errors.is_empty()
            && (self.incomplete
                || (self.includes && self.glob)
                || self.error_shadow
                || overrides
                || package.is_none_or(|p| p.library_name == "anyhow" || p.legacy(|| Some(target)))
                || !manifest.is_some_and(direct_anyhow))
        {
            for (file, line) in self.errors {
                reject(shadowed, file, line);
            }
        }
    }
}

// Only accept a direct crates.io dependency. A target-specific alternative,
// rename, path, workspace inheritance or patched source needs more evidence.
fn direct_anyhow(raw: &toml::Value) -> bool {
    raw.get("dependencies")
        .and_then(|d| d.get("anyhow"))
        .and_then(toml::Value::as_str)
        == Some("1")
        && dep_entries(raw)
            .iter()
            .filter(|(name, _)| *name == "anyhow")
            .count()
            == 1
}

fn reject<'a>(shadowed: &mut FxHashMap<&'a Path, usize>, file: &'a Path, line: usize) {
    let first = shadowed.entry(file).or_insert(line);
    *first = (*first).min(line);
}

pub(super) fn unattached<'a>(
    files: &FxHashMap<&'a Path, Option<syntax::Parsed>>,
    owners: &TargetOwners,
    shadowed: &mut FxHashMap<&'a Path, usize>,
) {
    for (&file, source) in files {
        let Some(source) = source else { continue };
        // A complete libtest inventory excludes external modules, item
        // expansions, extern crates and unknown attributes at module scope.
        if let Some(&line) = source.macro_names.get("cfg") {
            if source.test_names.is_none()
                || !owners.files.contains_key(file)
                || !source.macro_defs.is_empty()
                || source.origins.block_item
            {
                reject(shadowed, file, line);
            }
        }
        let calls = &source.origins;
        if let Some(line) = calls.assertions.into_iter().chain(calls.errors).min() {
            if !owners.files.contains_key(file) {
                reject(shadowed, file, line);
            }
        }
    }
}
