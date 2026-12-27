//! The single names a file uses, such as `price()`, `Price` or `price!()`.
use super::{Parsed, ScopedPath};
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use syn::ext::IdentExt;

/// The names already kept, by scope, then by block and kind of use.
pub(super) type SingleNames =
    FxHashMap<Vec<String>, FxHashMap<(Option<usize>, bool), FxHashSet<String>>>;

impl Parsed {
    /// Keep a name that no generic parameter explains. Resolution checks blocks.
    pub(super) fn record_single(&mut self, name: &syn::Ident, macro_call: bool) {
        let name = name.unraw().to_string();
        if matches!(name.as_str(), "self" | "Self")
            || (!macro_call && self.generic_types.contains(&name))
        {
            return;
        }
        if !self.single_names.contains_key(&self.scope) {
            self.single_names.insert(self.scope.clone(), fx_map());
        }
        let scope = self.single_names.get_mut(&self.scope);
        let names = scope.expect("the scope was just added");
        let names = names.entry((self.block, macro_call)).or_default();
        if !names.contains(&name) {
            names.insert(name.clone());
            self.singles.push(ScopedPath {
                block: self.block,
                scope: self.scope.clone(),
                segments: vec![name],
                absolute: false,
                import: Some(false),
                use_line: None,
                macro_call,
            });
        }
    }

    /// Drop the names that their own module explains. A macro and an item can
    /// share a name, so each explains only its own kind of use.
    pub(super) fn finish_names(&mut self) {
        let decls = self.decls.iter();
        let mut own: FxHashSet<_> = decls
            .map(|d| (&d.scope, &d.name, d.kind.is_macro()))
            .collect();
        // The path of an import is resolved by itself. A name that is also
        // called as a macro leaves open which of the two was imported.
        let calls = self.singles.iter().filter(|single| single.macro_call);
        let calls: FxHashSet<_> = calls.map(|s| (&s.scope, &s.segments[0])).collect();
        for binding in &self.bindings {
            if !calls.contains(&(&binding.path.scope, &binding.name)) {
                own.insert((&binding.path.scope, &binding.name, false));
            }
        }
        let bound: FxHashSet<_> = self
            .bindings
            .iter()
            .map(|b| (&b.path.scope, &b.name))
            .collect();
        for s in &self.singles {
            if bound.contains(&(&s.scope, &s.segments[0])) {
                self.used_bindings
                    .insert((s.scope.clone(), s.segments[0].clone()));
            }
        }
        for p in &self.paths {
            if p.import == Some(false)
                && !p.absolute
                && p.segments.len() >= 2
                && bound.contains(&(&p.scope, &p.segments[0]))
            {
                self.used_bindings
                    .insert((p.scope.clone(), p.segments[0].clone()));
            }
        }
        self.singles
            .retain(|s| !own.contains(&(&s.scope, &s.segments[0], s.macro_call)));
        self.single_names = fx_map();
    }
}
