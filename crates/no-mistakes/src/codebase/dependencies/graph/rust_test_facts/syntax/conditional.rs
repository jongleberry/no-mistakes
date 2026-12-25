//! Modules that only some builds have. A glob import can bring in the name in
//! the others.
use super::module_attributes::emitted;
use syn::Meta;

/// Whether a build can lack the item with these attributes.
pub(super) fn conditional(attributes: &[syn::Attribute]) -> bool {
    attributes.iter().any(|attribute| removes(&attribute.meta))
}

/// A `cfg`, or a `cfg_attr` that adds one. One that cannot be read counts.
fn removes(meta: &Meta) -> bool {
    meta.path().is_ident("cfg")
        || meta.path().is_ident("cfg_attr")
            && emitted(meta).is_none_or(|all| all.iter().any(removes))
}
