use super::{Binding, Parsed, ScopedPath};
use syn::ext::IdentExt;

impl Parsed {
    pub(super) fn add_binding(&mut self, name: String, path: &ScopedPath) {
        let bindings = match self.block {
            Some(index) => &mut self.blocks[index].bindings,
            None => &mut self.bindings,
        };
        bindings.push(Binding {
            name,
            path: path.clone(),
        });
    }

    pub(super) fn record_path(&mut self, path: &syn::Path, qualified: Option<&syn::QSelf>) {
        let module_segments = qualified.map_or(path.segments.len(), |qualifier| qualifier.position);
        if module_segments < 2 {
            return;
        }
        if !self.generic_types.is_empty()
            && path.leading_colon.is_none()
            && path.segments.first().is_some_and(|segment| {
                let name = segment.ident.unraw();
                self.generic_types
                    .iter()
                    .any(|generic| name == generic.as_str())
            })
        {
            return;
        }
        self.paths.push(ScopedPath {
            block: self.block,
            scope: self.scope.clone(),
            absolute: path.leading_colon.is_some(),
            import: Some(false),
            segments: path
                .segments
                .iter()
                .take(module_segments)
                .map(|segment| segment.ident.unraw().to_string())
                .collect(),
        });
    }
}
