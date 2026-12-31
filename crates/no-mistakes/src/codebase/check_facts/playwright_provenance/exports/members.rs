use super::{CheckFileFacts, Export, ExportKey, ExportLookup, ImportRef};
use crate::ast::namespace_path::{through, COMPUTED, SEPARATOR};

impl ExportLookup<'_> {
    pub(super) fn members(&self, facts: &CheckFileFacts, key: &ExportKey) -> Option<Export> {
        let (head, rest) = key.name.split_once(SEPARATOR).unwrap_or((&key.name, ""));
        let ts = &facts.ts;
        if head == COMPUTED {
            // Explore the possible exports, but never prove a computed call.
            let Export::Stars(mut targets) = self.stars(facts, key) else {
                return Some(Export::Uncertain);
            };
            targets.extend(ts.exported_bindings.iter().map(|binding| ExportKey {
                file: key.file.clone(),
                name: if rest.is_empty() {
                    binding.exported.as_str().into()
                } else {
                    through(&binding.exported, rest).into()
                },
            }));
            return Some(Export::Stars(targets));
        }
        if rest.is_empty() {
            return None;
        }
        if let Some((source, imported)) = ts.runtime_reexport(head) {
            let reference = ImportRef::new(source, &through(imported, rest));
            return Some(self.imported(&key.file, &reference, None, Vec::new()));
        }
        if let Some(binding) = ts.exported_bindings.iter().find(|b| b.exported == head) {
            let import = ts
                .imported_bindings
                .iter()
                .find(|b| !b.is_type_only && b.local == binding.local && b.imported == "*");
            return Some(import.map_or(Export::Unknown, |b| {
                self.imported(
                    &key.file,
                    &ImportRef::new(&b.specifier, rest),
                    None,
                    Vec::new(),
                )
            }));
        }
        Some(self.stars(facts, key))
    }

    pub(super) fn stars(&self, facts: &CheckFileFacts, key: &ExportKey) -> Export {
        let ts = &facts.ts;
        let mut stars = Vec::new();
        for specifier in &ts.star_reexport_specifiers {
            let reference = ImportRef::new(specifier, &key.name);
            if reference.is_playwright_test() {
                return if ts.star_reexport_specifiers.len() == 1 {
                    Export::Playwright(None, Vec::new())
                } else {
                    Export::Uncertain
                };
            }
            let Some(target) = self.local(&key.file, &reference) else {
                return Export::Uncertain;
            };
            stars.push(target);
        }
        Export::Stars(stars)
    }
}
