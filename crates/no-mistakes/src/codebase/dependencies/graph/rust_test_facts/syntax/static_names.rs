//! What the names in one file refer to, proven or not.
use super::macros::standard_name;
use super::Parsed;
use syn::ext::IdentExt;

pub(super) struct Names<'a> {
    pub(super) parsed: &'a Parsed,
    pub(super) unknown_glob: bool,
}

impl<'a> Names<'a> {
    /// The full `std` path a call names, when nothing in the file can give any
    /// of its parts another meaning.
    pub(super) fn canonical(&self, path: &syn::Path) -> Option<Vec<String>> {
        if path.segments.iter().any(|part| !part.arguments.is_none()) {
            return None;
        }
        let parts: Vec<String> = path
            .segments
            .iter()
            .map(|part| part.ident.unraw().to_string())
            .collect();
        let (first, rest) = parts.split_first()?;
        if self.declares("std") {
            return None;
        }
        if first == "std" {
            return Some(parts);
        }
        if path.leading_colon.is_some() || self.declares(first) {
            return None;
        }
        let mut full = self.imported(first)?.to_vec();
        if full.first().map(String::as_str) != Some("std") {
            return None;
        }
        full.extend(rest.iter().cloned());
        Some(full)
    }

    /// The name of a standard macro that the file cannot have replaced.
    pub(super) fn macro_name(&self, mac: &syn::Macro) -> Option<&'static str> {
        let name = standard_name(mac)?;
        let name = ["concat", "env", "format"]
            .into_iter()
            .find(|known| name == known)?;
        let replaced = self.parsed.macro_defs.iter().any(|def| def == name)
            || self.bindings().any(|binding| binding.name == name);
        if mac.path.get_ident().is_some() && (self.unknown_glob || replaced) {
            return None;
        }
        (!self.declares("std")).then_some(name)
    }

    fn bindings(&self) -> impl Iterator<Item = &'a super::Binding> {
        let blocks = self.parsed.blocks.iter().flat_map(|block| &block.bindings);
        self.parsed.bindings.iter().chain(blocks)
    }

    // Every `use` of the name must agree, since scopes are not told apart.
    fn imported(&self, name: &str) -> Option<&'a [String]> {
        let mut targets = self
            .bindings()
            .filter(|binding| binding.name == name)
            .map(|binding| binding.path.segments.as_slice());
        let first = targets.next()?;
        targets.all(|other| other == first).then_some(first)
    }

    // A local module or type of the same name takes over the path.
    fn declares(&self, name: &str) -> bool {
        let blocks = self
            .parsed
            .blocks
            .iter()
            .flat_map(|block| &block.type_names);
        self.parsed.modules.iter().any(|module| module.name == name)
            || self
                .parsed
                .inline_modules
                .iter()
                .any(|(_, module)| module == name)
            || self
                .parsed
                .types
                .iter()
                .chain(blocks)
                .any(|(_, declared)| declared == name)
            || (name == "std"
                && self
                    .bindings()
                    .any(|binding| binding.name == name && binding.path.segments != ["std"]))
    }
}
