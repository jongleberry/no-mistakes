use super::parse::{ParsedRustFile, RustUse};
use super::parse_attrs::{has_cfg_test, has_non_test_cfg};
use super::parse_bindings::{struct_ns, RustNs};
use super::resolve_exports::ModuleExports;
use super::resolve_index::{DeclKey, ModIndex, ModKey};

// Private enums also supply variants to local glob imports.
pub(super) fn record(out: &mut ParsedRustFile, module: &[String], item: &syn::ItemEnum) {
    // A partial list could incorrectly credit an outer declaration. Leave
    // configuration-dependent globs to the unresolved import diagnostic.
    if item.variants.iter().any(|v| has_non_test_cfg(&v.attrs)) { return; }
    let variants = item.variants.iter()
        .map(|v| (v.ident.to_string(), (struct_ns(&v.fields), has_cfg_test(&v.attrs)))).collect();
    out.enum_variants.insert((module.to_vec(), item.ident.to_string()), variants);
}

pub(super) fn resolve(
    file: &ParsedRustFile,
    import: &RustUse,
    module: &ModKey,
    index: &ModIndex,
    on_use: impl FnOnce(&DeclKey),
) -> Option<ModuleExports> {
    let [prefix, name] = import.segments.as_slice() else { return None };
    if prefix != "self" || import.is_reexport { return None; }
    let variants = file.enum_variants.get(&(import.mod_path.clone(), name.clone()))?;
    let owner = DeclKey { module: module.clone(), name: name.clone() };
    if index.decls.get(&owner).is_some_and(|(_, decl)| decl.ns.contains(RustNs::TYPE)) {
        on_use(&owner);
    }
    Some(ModuleExports { variants: variants.clone(), ..ModuleExports::default() })
}

impl ModuleExports {
    pub(super) fn variant_in(&self, name: &str, ns: RustNs, is_test: bool) -> bool {
        self.variants.get(name).is_some_and(|(variant, test_only)| {
            (!test_only || is_test) && variant.contains(ns)
        })
    }
}
