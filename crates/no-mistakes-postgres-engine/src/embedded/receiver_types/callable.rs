use super::{
    declared::{lookup_export, Declared},
    prove::Env,
    Module, Type,
};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Callable(bool),
    Invoke(bool),
    Parameter(usize),
}

pub(super) fn project(
    env: &Env<'_>,
    base: &Type,
    step: &Step,
    file: &Path,
    module: &Module,
) -> Result<Declared, String> {
    follow(
        env,
        base,
        step,
        file,
        module,
        !matches!(step, Step::Callable(_)),
    )
}

// The first name denotes a value. Types inside its signature use the type namespace.
fn follow(
    env: &Env<'_>,
    base: &Type,
    step: &Step,
    file: &Path,
    module: &Module,
    value_name: bool,
) -> Result<Declared, String> {
    env.spend()?;
    match base {
        Type::Name(name) => {
            let target = module
                .lookup(name, value_name)
                .ok_or_else(|| format!("missing declaration of {name}"))?;
            follow(
                env,
                target,
                &step.configured(module.executors.contains(name)),
                file,
                module,
                value_name && !matches!(target, Type::Name(_)),
            )
            .map_err(|reason| format!("{name}: {reason}"))
        }
        Type::Import(source, name) | Type::Executor(source, name) => {
            let missing = || format!("missing declaration of {name} from {source}");
            let (target, configured) = (env.resolve)(source, name, file).ok_or_else(missing)?;
            let imported = (env.lookup)(&target).ok_or_else(missing)?;
            let ((value, at, home), executor) =
                lookup_export(env, name, &target, imported, value_name)?;
            follow(
                env,
                &value,
                &step.configured(configured || executor || matches!(base, Type::Executor(..))),
                &at,
                &home,
                value_name && !matches!(value, Type::Name(_)),
            )
            .map_err(|reason| format!("{name}: {reason}"))
        }
        Type::Project(inner, prior) => {
            let (value, at, home) = project(env, inner, prior, file, module)?;
            follow(env, &value, step, &at, &home, false)
        }
        Type::Optional(inner)
            if matches!(step, Step::Parameter(_))
                || (env.absent_ok() && matches!(step, Step::Callable(_))) =>
        {
            follow(env, inner, step, file, module, value_name)
        }
        Type::Intersection(parts) if matches!(step, Step::Callable(true)) => {
            // Extra data properties cannot replace a configured call signature.
            let mut candidates = parts.iter().filter(
                |part| !matches!(part, Type::Object(_, false, bases, false) if bases.is_empty()),
            );
            match (candidates.next(), candidates.next()) {
                (Some(only), None) => follow(env, only, step, file, module, false),
                _ => Err("declare one callable executor with explicit data properties".into()),
            }
        }
        Type::Object(_, _, _, true) if matches!(step, Step::Callable(true)) => {
            Ok((base.clone(), file.to_path_buf(), module.clone()))
        }
        Type::Function(args, result) => {
            project_function(env, base, args, result, step, file, module)
        }
        Type::Gap(reason) | Type::Generic(reason) => Err(reason.to_string()),
        _ => Err("missing callable type".into()),
    }
}

fn project_function(
    env: &Env<'_>,
    base: &Type,
    args: &[Type],
    result: &Type,
    step: &Step,
    file: &Path,
    module: &Module,
) -> Result<Declared, String> {
    let ty = match step {
        Step::Callable(true) => base,
        Step::Callable(false) => return Err("unconfigured callable".into()),
        Step::Parameter(index) => args
            .get(*index)
            .ok_or_else(|| format!("missing parameter {}", index + 1))?,
        Step::Invoke(true) => {
            if let Some(declared) = promise(env, result, file, module)? {
                return Ok(declared);
            }
            result
        }
        Step::Invoke(false) => result,
    };
    if let Type::Gap(reason) = ty {
        return Err(reason.to_string());
    }
    Ok((ty.clone(), file.to_path_buf(), module.clone()))
}

// Callable identity must be on this alias chain, never a nested property.
impl Step {
    fn configured(&self, executor: bool) -> Self {
        if executor && matches!(self, Self::Callable(_)) {
            Self::Callable(true)
        } else {
            self.clone()
        }
    }
}

// Preserve the original executor name for non-promises. A promise's inner
// annotation, however, must resolve in the module declaring that promise.
fn promise(
    env: &Env<'_>,
    ty: &Type,
    file: &Path,
    module: &Module,
) -> Result<Option<Declared>, String> {
    env.spend()?;
    match ty {
        Type::Promise(inner) => Ok(Some((
            inner.as_ref().clone(),
            file.to_path_buf(),
            module.clone(),
        ))),
        Type::Name(name) => match module.names.get(name) {
            Some(target) => promise(env, target, file, module),
            None => Ok(None),
        },
        Type::Import(source, name) => {
            let Some((target, _)) = (env.resolve)(source, name, file) else {
                return Ok(None);
            };
            let Some(imported) = (env.lookup)(&target) else {
                return Ok(None);
            };
            // A failed optional projection must not discard a configured synchronous return.
            let Ok(((value, at, home), _)) = lookup_export(env, name, &target, imported, false)
            else {
                return Ok(None);
            };
            promise(env, &value, &at, &home)
        }
        _ => Ok(None),
    }
}
