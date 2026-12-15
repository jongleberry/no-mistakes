use super::{ImportScope, RustClientContext};
use syn::{GenericArgument, Path, PathArguments, Type};

pub(super) fn qualified_key(mod_stack: &[String], name: &str) -> String {
    if mod_stack.is_empty() {
        name.to_owned()
    } else {
        format!("{}::{name}", mod_stack.join("::"))
    }
}

pub(super) fn resolve_relative_segments(mod_stack: &[String], segs: &[String]) -> Option<String> {
    match segs.first().map(String::as_str) {
        Some("crate") => Some(segs[1..].join("::")),
        Some("self") => Some(joined(mod_stack, &segs[1..])),
        Some("super") => {
            let supers = segs.iter().take_while(|s| *s == "super").count();
            let keep = mod_stack.len().checked_sub(supers)?;
            Some(joined(&mod_stack[..keep], &segs[supers..]))
        }
        _ => Some(joined(mod_stack, segs)),
    }
}

fn joined(prefix: &[String], tail: &[String]) -> String {
    let mut parts = Vec::with_capacity(prefix.len() + tail.len());
    parts.extend(prefix.iter().cloned());
    parts.extend(tail.iter().cloned());
    parts.join("::")
}

impl RustClientContext {
    pub(super) fn resolve_struct_key(
        &self,
        path: &Path,
        current_mod: &[String],
        block_uses: &[ImportScope],
    ) -> Option<String> {
        let segs: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        let mod_scope = self.mod_scopes.get(&current_mod.join("::"));
        if let [single] = segs.as_slice() {
            for scope in block_uses.iter().rev() {
                if let Some(target) = scope.local_type_uses.get(single) {
                    return self
                        .struct_client_fields
                        .contains_key(target)
                        .then(|| target.clone());
                }
            }
            let local_key = qualified_key(current_mod, single);
            if self.declared_structs.contains(&local_key) {
                return self
                    .struct_client_fields
                    .contains_key(&local_key)
                    .then_some(local_key);
            }
            if let Some(target) = mod_scope.and_then(|s| s.local_type_uses.get(single)) {
                return self
                    .struct_client_fields
                    .contains_key(target)
                    .then(|| target.clone());
            }
            return None;
        }
        let rest = segs[1..].join("::");
        for scope in block_uses.iter().rev() {
            if let Some(prefix) = scope.local_type_uses.get(&segs[0]) {
                let alias_key = format!("{prefix}::{rest}");
                return self
                    .struct_client_fields
                    .contains_key(&alias_key)
                    .then_some(alias_key);
            }
        }
        if let Some(prefix) = mod_scope.and_then(|s| s.local_type_uses.get(&segs[0])) {
            let alias_key = format!("{prefix}::{rest}");
            if self.struct_client_fields.contains_key(&alias_key) {
                return Some(alias_key);
            }
            if self.declared_structs.contains(&alias_key) {
                return None;
            }
        }
        if let Some(candidate) = resolve_relative_segments(current_mod, &segs) {
            if self.struct_client_fields.contains_key(&candidate) {
                return Some(candidate);
            }
            if self.declared_structs.contains(&candidate) {
                return None;
            }
        }
        let raw = segs.join("::");
        self.struct_client_fields.contains_key(&raw).then_some(raw)
    }

    pub(in super::super) fn impl_self_type_key(
        &self,
        ty: &Type,
        current_mod: &[String],
    ) -> Option<String> {
        match ty {
            Type::Path(tp) if tp.qself.is_none() => {
                self.resolve_struct_key(&tp.path, current_mod, &[])
            }
            _ => None,
        }
    }
}

pub(super) fn unwrap_wrapper_type(path: &Path) -> Option<&Type> {
    let seg = path.segments.last()?;
    let name = seg.ident.to_string();
    if !matches!(
        name.as_str(),
        "Box" | "Arc" | "Rc" | "Option" | "OnceLock" | "OnceCell" | "Mutex" | "RwLock"
    ) {
        return None;
    }
    let PathArguments::AngleBracketed(args) = &seg.arguments else {
        return None;
    };
    args.args.iter().find_map(|arg| match arg {
        GenericArgument::Type(ty) => Some(ty),
        _ => None,
    })
}
