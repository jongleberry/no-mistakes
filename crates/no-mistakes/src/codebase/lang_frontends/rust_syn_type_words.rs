use crate::fx::{FxHashMap, FxHashSet};
use syn::{ExprPath, ItemType, Type};

/// A file can write a type as another word: `Self`, a `type` alias, or `<T>::`.
/// This reads such a path as `Type.member`, with the type itself.
#[derive(Default)]
pub(super) struct TypeWords<'ast> {
    /// The type of the `impl` being read, formatted lazily when `Self` appears.
    self_ty: Option<&'ast Type>,
    self_dotted: Option<String>,
    aliases: FxHashMap<String, String>,
    written: FxHashSet<String>,
}

impl<'ast> TypeWords<'ast> {
    /// Start an `impl` of `ty`. Returns what `leave` puts back.
    pub(super) fn enter(&mut self, ty: &'ast Type) -> (Option<&'ast Type>, Option<String>) {
        (self.self_ty.replace(ty), self.self_dotted.take())
    }

    pub(super) fn leave(&mut self, previous: (Option<&'ast Type>, Option<String>)) {
        self.self_ty = previous.0;
        self.self_dotted = previous.1;
    }

    fn resolve_self(&mut self) -> Option<&str> {
        if self.self_dotted.is_none() {
            self.self_dotted = dotted(self.self_ty?);
        }
        self.self_dotted.as_deref()
    }

    /// A dotted path as written, which may start with `Self`.
    pub(super) fn read(&mut self, path: &str) {
        if let Some(rest) = path.strip_prefix("Self.") {
            if let Some(ty) = self.resolve_self() {
                let expanded = format!("{ty}.{rest}");
                if !self.written.contains(&expanded) {
                    self.written.insert(expanded);
                }
            }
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
            Some(ty) if ty == "Self" => self.resolve_self().map(str::to_owned),
            ty => ty,
        };
        if let Some(ty) = ty {
            let expanded = format!("{ty}.{}", member.ident);
            if !self.written.contains(&expanded) {
                self.written.insert(expanded);
            }
        }
    }

    /// Every path read this way, with the aliases of the file followed.
    pub(super) fn finish(mut self, paths: &FxHashSet<String>) -> FxHashSet<String> {
        if self.aliases.is_empty() {
            return self.written;
        }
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
