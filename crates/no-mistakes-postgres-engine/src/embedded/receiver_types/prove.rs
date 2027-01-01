//! Proof that a receiver's declared type reaches a configured executor.
use super::{Module, Type};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Finds the file a named import resolves to, and whether it is a configured executor.
type Resolve<'r> = &'r dyn Fn(&str, &str, &Path) -> Option<(PathBuf, bool)>;

pub(super) struct Env<'r> {
    pub resolve: Resolve<'r>,
    pub lookup: &'r dyn Fn(&Path) -> Option<Module>,
    budget: Cell<usize>,
    absent_ok: bool,
}

impl<'r> Env<'r> {
    pub fn new(
        resolve: Resolve<'r>,
        lookup: &'r dyn Fn(&Path) -> Option<Module>,
        absent_ok: bool,
    ) -> Self {
        Self {
            resolve,
            lookup,
            budget: Cell::new(128),
            absent_ok,
        }
    }

    pub fn spend(&self) -> Result<(), String> {
        let left = self
            .budget
            .get()
            .checked_sub(1)
            .ok_or("cyclic or excessively complex receiver type")?;
        self.budget.set(left);
        Ok(())
    }
}

impl super::Request {
    pub(crate) fn allow_absent(&mut self) {
        for item in &mut self.0 {
            item.absent_ok = true;
        }
    }
}

pub(super) fn prove(
    env: &Env<'_>,
    ty: &Type,
    path: &[String],
    file: &Path,
    module: &Module,
) -> Result<(), String> {
    env.spend()?;
    match ty {
        Type::Executor(..) if path.is_empty() => Ok(()),
        Type::Executor(source, name) => {
            if (env.resolve)(source, name, file).is_none() {
                Err(format!("unresolved executor property {}", path[0]))
            } else {
                imported(env, source, name, path, file)
            }
        }
        Type::Generic(reason) | Type::Gap(reason) => Err(reason.to_string()),
        Type::Readonly(inner) if !module.names.contains_key("Readonly") => {
            prove(env, inner, path, file, module)
        }
        Type::Applied(name) if matches!(module.names.get(name), Some(Type::Executor(..))) => {
            prove(env, &module.names[name], path, file, module)
        }
        Type::Readonly(_) | Type::Applied(_) => Err("generic or qualified type".into()),
        Type::Promise(_) => Err("unawaited promise is not an executor".into()),
        Type::Project(base, step) => {
            let (value, at, home) = super::callable::project(env, base, step, file, module)?;
            prove(env, &value, path, &at, &home)
        }
        Type::Function(..) | Type::Method(_) => Err("method is not an executor".into()),
        Type::Name(name) if path.is_empty() && module.executors.contains(name) => Ok(()),
        Type::Name(name) => {
            let target = module
                .names
                .get(name)
                .ok_or_else(|| format!("unresolved type {name}"))?;
            prove(env, target, path, file, module)
        }
        Type::Import(source, name) => imported(env, source, name, path, file),
        Type::Object(fields, indexed, bases, _) => {
            object(env, (fields, *indexed, bases), path, file, module)
        }
        Type::Optional(inner) if env.absent_ok => prove(env, inner, path, file, module),
        Type::Optional(_) => Err("property can be undefined".into()),
        Type::Union(members) => members.iter().try_for_each(|member| {
            prove(env, member, path, file, module)
                .map_err(|reason| format!("non-executor union member: {reason}"))
        }),
        Type::Intersection(members) => intersection(env, members, path, file, module),
        Type::Call(base, method, awaited) => {
            let (returned, at, home) =
                super::declared::method_return(env, base, method, file, module)?;
            let returned = match returned {
                Type::Promise(inner) if *awaited => *inner,
                other => other,
            };
            prove(env, &returned, path, &at, &home)
                .map_err(|reason| format!("{method}() returns: {reason}"))
        }
    }
}

fn imported(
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
        super::declared::exported(env, name, &target, imported).map_err(|_| missing())?;
    if executor && path.is_empty() {
        return Ok(());
    }
    prove(env, &value, path, &at, &home)
}

fn object(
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
            super::callable::project(env, query, &super::Step::Callable(false), file, module)
                .map_err(|_| "object is not a configured executor")?;
            return Ok(());
        }
    }
    let (key, rest) = path
        .split_first()
        .ok_or("object is not a configured executor")?;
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
fn intersection(
    env: &Env<'_>,
    members: &[Type],
    path: &[String],
    file: &Path,
    module: &Module,
) -> Result<(), String> {
    if let Some(reason) = members
        .iter()
        .find_map(|member| super::declared::opaque(env, member, file, module))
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
