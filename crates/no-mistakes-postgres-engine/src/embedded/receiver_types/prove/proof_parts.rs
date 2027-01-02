use super::super::{callable, declared, Module, Step, Type};
use super::{prove, Env};
use std::collections::BTreeMap;
use std::path::Path;

pub(super) fn imported(
    env: &Env<'_>,
    source: &str,
    name: &str,
    path: &[String],
    file: &Path,
) -> Result<(), String> {
    let missing = || format!("unresolved type {name} from {source}");
    let (target, configured) = (env.resolve)(source, name, file).ok_or_else(missing)?;
    if configured && path.is_empty() {
        return Ok(());
    }
    let imported = (env.lookup)(&target).ok_or_else(missing)?;
    let ((value, at, home), executor) =
        declared::exported(env, name, &target, imported).map_err(|_| missing())?;
    if executor && path.is_empty() {
        return Ok(());
    }
    prove(env, &value, path, &at, &home)
}

pub(super) fn object(
    env: &Env<'_>,
    (fields, indexed, bases): (&BTreeMap<String, Type>, bool, &[Type]),
    path: &[String],
    file: &Path,
    module: &Module,
) -> Result<(), String> {
    if path.is_empty() {
        if let Some(query) = fields.get("query").and_then(|ty| match ty {
            Type::Optional(inner) if env.absent_ok => Some(inner.as_ref()),
            ty @ (Type::Name(_) | Type::Import(..) | Type::Executor(..)) => Some(ty),
            _ => None,
        }) {
            callable::project(env, query, &Step::Callable(false), file, module)
                .map_err(|_| "object is not a configured executor; annotate the receiver or its query property with a configured executor type")?;
            return Ok(());
        }
    }
    let (key, rest) = path
        .split_first()
        .ok_or_else(|| match fields.get("query") {
            Some(Type::Method(signatures)) if signatures.len() > 1 => {
                "overloaded query does not identify an executor; configure the receiver type"
            }
            _ => "object is not a configured executor",
        })?;
    if !fields.contains_key(key)
        && bases
            .iter()
            .any(|base| prove(env, base, path, file, module).is_ok())
    {
        return Ok(());
    }
    let field = fields.get(key).ok_or_else(|| {
        if indexed {
            format!("property {key} supplied only by index signature")
        } else {
            format!("missing property {key}")
        }
    })?;
    prove(env, field, rest, file, module).map_err(|reason| format!("{key}: {reason}"))
}

/// A property found on any member counts. A member that is `any` or `unknown`
/// makes the whole intersection untrustworthy.
pub(super) fn intersection(
    env: &Env<'_>,
    members: &[Type],
    path: &[String],
    file: &Path,
    module: &Module,
) -> Result<(), String> {
    if let Some(reason) = members
        .iter()
        .find_map(|member| declared::opaque(env, member, file, module))
    {
        return Err(format!("intersection member: {reason}"));
    }
    let mut first = None;
    for member in members {
        match prove(env, member, path, file, module) {
            Ok(()) => return Ok(()),
            Err(reason) => {
                first.get_or_insert(reason);
            }
        }
    }
    Err(first.unwrap_or_else(|| "empty intersection".into()))
}
