use super::{Binding, Parsed, ScopedPath, Visible};
use syn::ext::IdentExt;

impl Parsed {
    pub(super) fn add_binding(&mut self, name: String, path: &ScopedPath, visible: Visible) {
        let bindings = match self.block {
            Some(index) => &mut self.blocks[index].bindings,
            None => &mut self.bindings,
        };
        bindings.push(Binding {
            name,
            path: path.clone(),
            visible,
        });
    }

    pub(super) fn record_path(&mut self, path: &syn::Path, qualified: Option<&syn::QSelf>) {
        self.record_use_of(path, qualified, false);
    }

    pub(super) fn record_macro_call(&mut self, path: &syn::Path) {
        self.record_use_of(path, None, true);
    }

    pub(super) fn is_generic_start(&self, path: &syn::Path) -> bool {
        !self.generic_types.is_empty()
            && path.leading_colon.is_none()
            && path.segments.first().is_some_and(|segment| {
                let name = segment.ident.unraw();
                self.generic_types
                    .iter()
                    .any(|generic| name == generic.as_str())
            })
    }

    fn push_resolved_path(&mut self, absolute: bool, macro_call: bool, mut segments: Vec<String>) {
        if !absolute && segments.first().is_some_and(|s| s == "Self") {
            if let Some((self_block, self_abs, self_segs)) = &self.self_ty {
                let mut expanded = self_segs.clone();
                expanded.extend(segments.drain(1..));
                self.paths.push(ScopedPath {
                    block: *self_block,
                    scope: self.scope.clone(),
                    absolute: *self_abs,
                    import: Some(false),
                    use_line: None,
                    macro_call,
                    segments: expanded,
                });
                return;
            }
        }
        self.paths.push(ScopedPath {
            block: self.block,
            scope: self.scope.clone(),
            absolute,
            import: Some(false),
            use_line: None,
            macro_call,
            segments,
        });
    }

    fn record_use_of(
        &mut self,
        path: &syn::Path,
        qualified: Option<&syn::QSelf>,
        macro_call: bool,
    ) {
        if let Some(qualifier) = qualified.filter(|q| q.position == 0) {
            if let syn::Type::Path(ty) = qualifier.ty.as_ref() {
                if ty.qself.is_none()
                    && !path.segments.is_empty()
                    && !self.is_generic_start(&ty.path)
                {
                    let segments = ty
                        .path
                        .segments
                        .iter()
                        .chain(&path.segments)
                        .map(|segment| segment.ident.unraw().to_string())
                        .collect();
                    self.push_resolved_path(ty.path.leading_colon.is_some(), macro_call, segments);
                }
            }
            return;
        }
        let module_segments = qualified.map_or(path.segments.len(), |qualifier| qualifier.position);
        if module_segments < 2 {
            // `<T as Trait>::name` names the trait. `<T>::name` is handled above.
            if module_segments == 1 && path.leading_colon.is_none() {
                self.record_single(&path.segments[0].ident, macro_call);
            }
            return;
        }
        if self.is_generic_start(path) {
            return;
        }
        let segments = path
            .segments
            .iter()
            .take(module_segments)
            .map(|segment| segment.ident.unraw().to_string())
            .collect();
        self.push_resolved_path(path.leading_colon.is_some(), macro_call, segments);
    }
}
