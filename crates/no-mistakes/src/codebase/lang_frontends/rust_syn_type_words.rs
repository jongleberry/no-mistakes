use crate::fx::FxHashSet;
use std::collections::{BTreeMap, BTreeSet};
use syn::{ExprPath, ItemType, Type};

/// A file can write a type as another word: `Self`, a `type` alias, or `<T>::`.
/// This reads such a path as `Type.member`, with the type itself.
#[derive(Default)]
pub(super) struct TypeWords {
    /// The type of the `impl` being read.
    self_type: Option<String>,
    aliases: BTreeMap<String, String>,
    written: BTreeSet<String>,
}

impl TypeWords {
    /// Start an `impl` of `ty`. Returns what `leave` puts back.
    pub(super) fn enter(&mut self, ty: &Type) -> Option<String> {
        std::mem::replace(&mut self.self_type, dotted(ty))
    }

    pub(super) fn leave(&mut self, previous: Option<String>) {
        self.self_type = previous;
    }

    /// A dotted path as written, which may start with `Self`.
    pub(super) fn read(&mut self, path: &str) {
        if let (Some(ty), Some(rest)) = (&self.self_type, path.strip_prefix("Self.")) {
            self.written.insert(format!("{ty}.{rest}"));
        }
    }

    pub(super) fn alias(&mut self, item: &ItemType) {
        if let Some(target) = dotted(&item.ty) {
            self.aliases.insert(item.ident.to_string(), target);
        }
    }

    /// `<Type>::member` and `<Type as Trait>::member`.
    pub(super) fn qualified(&mut self, node: &ExprPath) {
        let (Some(qself), Some(member)) = (&node.qself, node.path.segments.last()) else {
            return;
        };
        let ty = match dotted(&qself.ty) {
            Some(ty) if ty == "Self" => self.self_type.clone(),
            ty => ty,
        };
        if let Some(ty) = ty {
            self.written.insert(format!("{ty}.{}", member.ident));
        }
    }

    /// Every path read this way, with the aliases of the file followed.
    pub(super) fn finish(mut self, paths: &FxHashSet<String>) -> BTreeSet<String> {
        let all = paths.iter().chain(&self.written);
        let through: Vec<_> = all.filter_map(|path| self.unaliased(path)).collect();
        self.written.extend(through);
        self.written
    }

    fn unaliased(&self, path: &str) -> Option<String> {
        let (before, member) = path.rsplit_once('.')?;
        let word = before.rsplit('.').next()?;
        let mut target = self.aliases.get(word)?;
        // An alias of an alias. The count stops a cycle.
        for _ in 0..self.aliases.len() {
            target = self.aliases.get(target).unwrap_or(target);
        }
        Some(format!("{target}.{member}"))
    }
}

fn dotted(ty: &Type) -> Option<String> {
    let Type::Path(path) = ty else {
        return None;
    };
    if path.qself.is_some() {
        return None;
    }
    let segments = path.path.segments.iter();
    let names: Vec<_> = segments.map(|segment| segment.ident.to_string()).collect();
    Some(names.join("."))
}
