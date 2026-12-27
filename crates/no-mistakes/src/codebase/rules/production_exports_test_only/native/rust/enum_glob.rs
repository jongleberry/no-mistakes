use super::parse::{ParsedRustFile, RustUse};
use syn::{punctuated::Punctuated, Meta, Token};
use super::parse_bindings::{struct_ns, RustNs};
use super::resolve_exports::ModuleExports;
use super::resolve_index::{DeclKey, ModIndex, ModKey};

// Only cfg can remove a variant. cfg_attr can introduce another cfg_attr,
// but ordinary attributes like allow or serde do not affect visibility.
fn can_remove(meta: &Meta) -> bool {
    if !meta.path().is_ident("cfg_attr") {
        return meta.path().is_ident("cfg");
    }
    let Meta::List(list) = meta else { return true };
    let Ok(args) = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated) else {
        return true;
    };
    args.iter().skip(1).any(can_remove)
}

// The same spelling may have different constructors under exclusive cfgs.
pub(super) fn record(out: &mut ParsedRustFile, module: &[String], item: &syn::ItemEnum) {
    let mut variants = super::parse::VariantNamespaces::new();
    for variant in &item.variants {
        let conditional = variant.attrs.iter().any(|attr| can_remove(&attr.meta));
        variants.entry(variant.ident.to_string()).or_default()
            .push((struct_ns(&variant.fields), conditional));
    }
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
        // A possible variant prevents proving a test use of an outer export.
        // In production, only a definite variant rules out an outer use.
        self.variants.get(name).is_some_and(|variants| {
            variants.iter().any(|(variant, conditional)| {
                (is_test || !conditional) && variant.contains(ns)
            })
        })
    }
}
