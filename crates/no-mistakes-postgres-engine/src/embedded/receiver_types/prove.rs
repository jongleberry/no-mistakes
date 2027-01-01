//! Proof that a receiver's declared type reaches a configured executor.
use super::{Module, Type};
use proof_parts::{imported, intersection, object};
use std::cell::Cell;
use std::path::{Path, PathBuf};

mod proof_parts;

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

    pub(super) fn absent_ok(&self) -> bool {
        self.absent_ok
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

impl super::Requirement {
    fn prove(
        &self,
        file: &Path,
        module: &Module,
        resolve: &impl Fn(&str, &str, &Path) -> Option<(PathBuf, bool)>,
        lookup: &impl Fn(&Path) -> Option<Module>,
    ) -> Result<(), String> {
        let env = Env::new(resolve, lookup, self.absent_ok);
        prove(&env, &self.ty, &self.path, file, module)
            .map_err(|error| self.reason.map_or(error, String::from))
    }
}

impl super::Request {
    pub(crate) fn allow_absent(&mut self) {
        for item in &mut self.0 {
            item.absent_ok = true;
        }
    }

    pub fn prove(
        &self,
        file: &Path,
        module: &Module,
        resolve: &impl Fn(&str, &str, &Path) -> Option<(PathBuf, bool)>,
        lookup: &impl Fn(&Path) -> Option<Module>,
    ) -> Result<(), String> {
        self.0
            .iter()
            .try_for_each(|item| item.prove(file, module, resolve, lookup))
    }

    /// Proves arms in request order. Once a failure and executor evidence are
    /// both present, later arms cannot change the choice outcome and are not
    /// evaluated; the returned prefix therefore aligns with the request order.
    pub fn prove_each(
        &self,
        file: &Path,
        module: &Module,
        resolve: &impl Fn(&str, &str, &Path) -> Option<(PathBuf, bool)>,
        lookup: &impl Fn(&Path) -> Option<Module>,
    ) -> Vec<Result<(), String>> {
        let mut proofs = Vec::new();
        let mut failed = false;
        let mut evidence = false;
        for item in &self.0 {
            if failed && evidence {
                break;
            }
            let proof = item.prove(file, module, resolve, lookup);
            failed |= proof.is_err();
            evidence |= proof.is_ok() || item.configured_executor_key;
            proofs.push(proof);
        }
        proofs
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
        Type::Executor(source, name) => executor(env, source, name, path, file),
        Type::Generic(reason) | Type::Gap(reason) => Err(reason.to_string()),
        Type::Readonly(inner) if !module.names.contains_key("Readonly") => {
            prove(env, inner, path, file, module)
        }
        Type::Applied(name) if matches!(module.names.get(name), Some(Type::Executor(..))) => {
            prove(env, &module.names[name], path, file, module)
        }
        Type::Readonly(_) | Type::Applied(_) => {
            Err("generic or qualified type; use a concrete named executor type".into())
        }
        Type::Promise(_) => Err("unawaited promise is not an executor".into()),
        Type::Project(base, step) => {
            let (value, at, home) = super::callable::project(env, base, step, file, module)?;
            prove(env, &value, path, &at, &home)
        }
        Type::Function(..) | Type::Method(_) => Err("method is not an executor".into()),
        Type::Qualified(base, member) => {
            let missing = "unresolved namespace member; import the executor type by name";
            let source = module.defaults.get(base).ok_or(missing)?;
            let (target, _) = (env.resolve)(source, member, file).ok_or(missing)?;
            let home = (env.lookup)(&target).ok_or(missing)?;
            let ty = home.default_members.get(member).ok_or(missing)?;
            prove(env, ty, path, &target, &home)
        }
        Type::Name(name) if path.is_empty() && module.executors.contains(name) => Ok(()),
        Type::Name(name) => named(env, name, path, file, module),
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
            super::overloads::call(env, base, method, *awaited, path, file, module)
        }
    }
}

fn executor(
    env: &Env<'_>,
    source: &str,
    name: &str,
    path: &[String],
    file: &Path,
) -> Result<(), String> {
    if (env.resolve)(source, name, file).is_none() {
        Err(format!("unresolved executor property {}", path[0]))
    } else {
        imported(env, source, name, path, file)
    }
}

fn named(
    env: &Env<'_>,
    name: &str,
    path: &[String],
    file: &Path,
    module: &Module,
) -> Result<(), String> {
    let target = module
        .names
        .get(name)
        .ok_or_else(|| format!("unresolved type {name}"))?;
    prove(env, target, path, file, module)
}
