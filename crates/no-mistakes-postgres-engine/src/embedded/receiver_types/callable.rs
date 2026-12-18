use super::{
    declared::{exported, Declared},
    prove::Env,
    Module, Type,
};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Callable,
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
    env.spend()?;
    match base {
        Type::Name(name) => {
            let target = module
                .names
                .get(name)
                .ok_or_else(|| format!("missing declaration of {name}"))?;
            project(env, target, step, file, module).map_err(|reason| format!("{name}: {reason}"))
        }
        Type::Import(source, name) | Type::Executor(source, name) => {
            let missing = || format!("missing declaration of {name} from {source}");
            let (target, _) = (env.resolve)(source, name, file).ok_or_else(missing)?;
            let imported = (env.lookup)(&target).ok_or_else(missing)?;
            let ((value, at, home), _) = exported(env, name, &target, imported)?;
            project(env, &value, step, &at, &home).map_err(|reason| format!("{name}: {reason}"))
        }
        Type::Project(inner, prior) => {
            let (value, at, home) = project(env, inner, prior, file, module)?;
            project(env, &value, step, &at, &home)
        }
        Type::Object(_, _, _, true) if matches!(step, Step::Callable) => {
            Ok((base.clone(), file.to_path_buf(), module.clone()))
        }
        Type::Function(args, result) => {
            let ty = match step {
                Step::Callable => base,
                Step::Parameter(index) => args
                    .get(*index)
                    .ok_or_else(|| format!("missing parameter {}", index + 1))?,
                Step::Invoke(awaited) => match result.as_ref() {
                    Type::Promise(inner) if *awaited => inner.as_ref(),
                    other => other,
                },
            };
            if let Type::Gap(reason) = ty {
                return Err(reason.to_string());
            }
            Ok((ty.clone(), file.to_path_buf(), module.clone()))
        }
        Type::Gap(reason) | Type::Generic(reason) => Err(reason.to_string()),
        _ => Err("missing callable type".into()),
    }
}
