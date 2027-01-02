//! Declaration lookups behind a receiver proof: what a module exports under a
//! name (through `export *` too) and what a declared method returns.
use super::prove::Env;
use super::{MethodCall, Module, Type};
use std::path::{Path, PathBuf};

/// A declaration with the file and module its own names resolve in.
pub(super) type Declared = (Type, PathBuf, Module);

/// A declaration found by export name, and whether its own module configures it as an executor.
pub(super) type Exported = (Declared, bool);

pub(super) fn exported(
    env: &Env<'_>,
    name: &str,
    file: &Path,
    module: Module,
) -> Result<Exported, String> {
    lookup_export(env, name, file, module, false)
}

impl Module {
    pub(super) fn lookup(&self, name: &str, value: bool) -> Option<&Type> {
        if value {
            self.values.get(name)
        } else {
            self.names.get(name)
        }
    }
}

pub(super) fn lookup_export(
    env: &Env<'_>,
    name: &str,
    file: &Path,
    module: Module,
    value: bool,
) -> Result<Exported, String> {
    env.spend()?;
    let (exports, stars) = if value {
        (&module.value_exports, &module.value_stars)
    } else {
        (&module.exports, &module.stars)
    };
    if let Some(local) = exports.get(name) {
        let value = module
            .lookup(local, value)
            .cloned()
            .ok_or_else(|| format!("unresolved export {name}"))?;
        let executor = module.executors.contains(local);
        return Ok(((value, file.to_path_buf(), module), executor));
    }
    for source in stars.clone() {
        let Some((target, _)) = (env.resolve)(&source, name, file) else {
            continue;
        };
        let Some(next) = (env.lookup)(&target) else {
            continue;
        };
        if let Ok(found) = lookup_export(env, name, &target, next, value) {
            return Ok(found);
        }
    }
    Err(format!("unresolved export {name}"))
}

/// Collect all viable signatures before deciding whether any match. An
/// intersection can contribute overloads from several declaration files.
pub(super) fn method_returns(
    env: &Env<'_>,
    base: &Type,
    method: &MethodCall,
    file: &Path,
    module: &Module,
) -> Result<Vec<Declared>, String> {
    let mut missing = None;
    let matches = candidates(env, base, method, file, module, &mut missing)?;
    match missing {
        Some(reason) if matches.is_empty() => Err(reason),
        _ => Ok(matches),
    }
}

// Interface parents must agree on any shared member. Defer a missing
// declaration until all siblings have been visited, but never discard a
// known member, an invalid signature or a proof budget error.
fn candidates(
    env: &Env<'_>,
    base: &Type,
    method: &MethodCall,
    file: &Path,
    module: &Module,
    missing: &mut Option<String>,
) -> Result<Vec<Declared>, String> {
    env.spend()?;
    match base {
        Type::Name(name) => {
            let Some(target) = module.names.get(name) else {
                missing.get_or_insert_with(|| format!("unresolved type {name}"));
                return Ok(Vec::new());
            };
            candidates(env, target, method, file, module, missing)
        }
        Type::Import(source, name) | Type::Executor(source, name) => {
            let declaration = (env.resolve)(source, name, file)
                .and_then(|(target, _)| exported(env, name, &target, (env.lookup)(&target)?).ok());
            let Some(((value, at, home), _)) = declaration else {
                missing.get_or_insert_with(|| format!("no declaration of {name} from {source}"));
                return Ok(Vec::new());
            };
            candidates(env, &value, method, &at, &home, missing)
        }
        Type::Object(fields, _, bases, _) => match fields.get(&method.name) {
            Some(Type::Method(signatures)) => {
                let mut matches = Vec::new();
                for signature in signatures.iter().filter(|s| method.matches(s)) {
                    env.spend()?;
                    matches.push((signature.result.clone(), file.to_path_buf(), module.clone()));
                }
                Ok(matches)
            }
            Some(_) => Err(format!("{} is not a method", method.name)),
            None => {
                let mut matches = Vec::new();
                for base in bases {
                    matches.extend(candidates(env, base, method, file, module, missing)?);
                }
                Ok(matches)
            }
        },
        Type::Optional(inner) => candidates(env, inner, method, file, module, missing),
        Type::Intersection(members) => {
            if let Some(reason) = members
                .iter()
                .find_map(|member| opaque(env, member, file, module))
            {
                return Err(format!("intersection member: {reason}"));
            }
            // An unreadable intersection member could add a matching overload.
            let mut matches = Vec::new();
            for member in members {
                matches.extend(method_returns(env, member, method, file, module)?);
            }
            Ok(matches)
        }
        Type::Gap(reason) | Type::Generic(reason) => Err(reason.to_string()),
        _ => Err(format!("method {} is not on a declared type", method.name)),
    }
}

/// Why `ty` cannot be trusted as a declared type: it is, or aliases, `any`,
/// `unknown` or a generic. A property on another member cannot rescue it.
pub(super) fn opaque(env: &Env<'_>, ty: &Type, file: &Path, module: &Module) -> Option<String> {
    if env.spend().is_err() {
        return Some("cyclic or excessively complex receiver type".into());
    }
    match ty {
        Type::Gap(reason) | Type::Generic(reason) => Some(reason.to_string()),
        Type::Readonly(inner) if !module.names.contains_key("Readonly") => {
            opaque(env, inner, file, module)
        }
        Type::Applied(name) if matches!(module.names.get(name), Some(Type::Executor(..))) => None,
        Type::Readonly(_) | Type::Applied(_) | Type::Qualified(..) => {
            Some("generic or qualified type".into())
        }
        Type::Intersection(parts) => parts
            .iter()
            .find_map(|part| opaque(env, part, file, module)),
        Type::Name(name) => opaque(env, module.names.get(name)?, file, module),
        Type::Import(source, name) => {
            let (target, _) = (env.resolve)(source, name, file)?;
            let imported = (env.lookup)(&target)?;
            let ((value, at, home), _) = exported(env, name, &target, imported).ok()?;
            opaque(env, &value, &at, &home)
        }
        _ => None,
    }
}
