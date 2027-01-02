// macro_rules! takes effect in source order and reaches nested modules.
// Named imports apply throughout their module or block, even before the use.
#[derive(Clone, Copy, Default)]
pub(in super::super) struct EmbedScope {
    local: Names,
    imported: Names,
}

#[derive(Clone, Copy, Default)]
struct Names {
    string: bool,
    bytes: bool,
}

impl Names {
    fn insert(&mut self, name: &str) {
        match name {
            "include_str" => self.string = true,
            "include_bytes" => self.bytes = true,
            _ => {}
        }
    }
}

impl EmbedScope {
    pub(in super::super) fn define(&mut self, name: Option<&str>) {
        if let Some(name) = name {
            self.local.insert(name);
        }
    }

    pub(in super::super) fn enter_module(&mut self) {
        self.imported = Names::default();
    }

    pub(super) fn import(&mut self, name: &syn::Ident, root: Option<&syn::Ident>) {
        use syn::ext::IdentExt;
        if !root.is_some_and(|root| *root == "std" || *root == "core") {
            self.imported.insert(&name.unraw().to_string());
        }
    }

    pub(in super::super) fn shadows(self, mac: &syn::Macro) -> bool {
        mac.path.get_ident().is_some_and(|name| {
            (*name == "include_str" && (self.local.string || self.imported.string))
                || (*name == "include_bytes" && (self.local.bytes || self.imported.bytes))
        })
    }
}
