use super::parse::RustPathRef;
use super::parse_bindings::RustNs;
use super::resolve_index::{ModIndex, ModKey};
use super::resolve_paths::extend_mod;
use super::resolve_reexports::descend_modules;
use super::resolve_scope::FileScopes;
use super::resolve_vis::visible_module;

pub(super) enum External {
    Type,
    Unknown(usize),
}

// Only classify namespaces guaranteed by the standard library. An external
// value leaves a module visible. For unknown imports keep looking, so we
// report uncertainty only when there is an actual competing declaration.
pub(super) fn external(path: &[String], line: usize) -> Option<External> {
    match path {
        [root, module, name]
            if matches!(root.as_str(), "std" | "core")
                && module == "time"
                && matches!(name.as_str(), "Duration" | "Instant" | "SystemTime") =>
        {
            Some(External::Type)
        }
        [root, module, _] if matches!(root.as_str(), "std" | "core") && module == "primitive" => {
            Some(External::Type)
        }
        [root, float, module, _]
            if matches!(root.as_str(), "std" | "core")
                && matches!(float.as_str(), "f32" | "f64")
                && module == "consts" =>
        {
            None
        }
        _ => Some(External::Unknown(line)),
    }
}

/// Look up a qualified prefix in lexical order, expanding globs on demand.
pub(super) fn module_bindings(
    scopes: &FileScopes,
    pref: &RustPathRef,
    name: &str,
    is_test: bool,
    cur: &ModKey,
    idx: &ModIndex,
    ambiguous: &mut Option<usize>,
) -> (Vec<ModKey>, bool) {
    let mut targets = Vec::new();
    for len in (0..=pref.scope.len()).rev() {
        let scope = pref.scope[..len].to_vec();
        let key = (pref.mod_path.clone(), scope.clone(), name.to_owned());
        let type_key = (key.0.clone(), scope.clone(), key.2.clone(), RustNs::TYPE);
        let mut shadowed = false;
        for (test, aliases, explicit) in [
            (true, &scopes.test_mod_aliases, &scopes.test_explicit),
            (false, &scopes.prod_mod_aliases, &scopes.prod_explicit),
        ] {
            if test && !is_test {
                continue;
            }
            if let Some(modules) = aliases.get(&key) {
                targets.extend_from_slice(modules);
            }
            shadowed |= explicit
                .get(&type_key)
                .is_some_and(|bindings| bindings.iter().any(|b| !b.is_cfg_gated));
            if shadowed {
                break;
            }
        }
        if !shadowed && !is_test {
            match scopes.prod_external_uses.get(&key) {
                Some(External::Type) => shadowed = true,
                Some(External::Unknown(line)) => *ambiguous = Some(*line),
                None => {}
            }
        }
        if shadowed || (is_test && scopes.external_uses.get(&key) == Some(&true)) {
            let physical = len == 0
                && idx
                    .known_mods
                    .contains(&extend_mod(cur, std::slice::from_ref(&key.2)));
            return (targets, !physical);
        }
        if let Some(globs) = scopes.module_globs.get(&(pref.mod_path.clone(), scope)) {
            // An unknown external re-export can be a value. Only a definite module wins.
            for test in [true, false] {
                if test && !is_test {
                    continue;
                }
                let mut definite_module = false;
                for (_, cfg, module) in globs.iter().filter(|(t, ..)| *t == test) {
                    if let Some(exports) = idx.exports_cache.get(module) {
                        shadowed |= !cfg && exports.shadows_module(name, cur, idx);
                    }
                    let child = extend_mod(module, std::slice::from_ref(&key.2));
                    for (candidate, path_cfg) in descend_modules(child, idx) {
                        if !visible_module(cur, &candidate, idx) {
                            continue;
                        }
                        definite_module |= !cfg && !path_cfg;
                        targets.push(candidate);
                    }
                }
                if definite_module || (!test && shadowed) {
                    return (targets, true);
                }
            }
        }
    }
    (targets, false)
}
