//! Owned receiver annotations survive the AST pass. Only named imports need
//! the request's resolver, and every union branch must prove the same path.
use super::EmbeddedSqlOptions;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
mod syntax;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Type {
    Executor,
    Name(String),
    Import(String, String),
    Object(BTreeMap<String, Type>, bool, Vec<Type>),
    Union(Vec<Type>),
    Generic(&'static str),
    Gap(&'static str),
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Module {
    names: BTreeMap<String, Type>,
    exports: BTreeMap<String, String>,
}

#[derive(Default, Debug)]
pub(crate) struct Parameters {
    pub module: Module,
    annotations: BTreeMap<u32, Type>,
    pub shadows: Vec<(String, oxc_span::Span)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request(Type, Vec<String>);

impl Parameters {
    pub(crate) fn contains(&self, start: u32) -> bool {
        self.annotations.contains_key(&start)
    }

    pub(crate) fn request(&self, start: u32, path: Vec<String>) -> Option<Request> {
        let ty = self.annotations.get(&start)?;
        Some(Request(ty.clone(), path))
    }
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub module: Module,
    pub requests: BTreeMap<u32, Request>,
    pub proven: std::collections::BTreeSet<u32>,
}

impl Request {
    pub(crate) fn requires_strict_proof(&self) -> bool {
        matches!(self.0, Type::Union(_) | Type::Generic(_))
    }

    pub fn prove<'a>(
        &self,
        file: &Path,
        module: &'a Module,
        resolve: &impl Fn(&str, &str, &Path) -> Option<(PathBuf, bool)>,
        lookup: &impl Fn(&Path) -> Option<&'a Module>,
    ) -> Result<(), String> {
        let mut budget = 128;
        prove(&self.0, &self.1, file, module, resolve, lookup, &mut budget)
    }
}

fn prove<'a>(
    ty: &Type,
    path: &[String],
    file: &Path,
    module: &'a Module,
    resolve: &impl Fn(&str, &str, &Path) -> Option<(PathBuf, bool)>,
    lookup: &impl Fn(&Path) -> Option<&'a Module>,
    budget: &mut usize,
) -> Result<(), String> {
    *budget = budget
        .checked_sub(1)
        .ok_or("cyclic or excessively complex receiver type")?;
    match ty {
        Type::Executor if path.is_empty() => Ok(()),
        Type::Executor => Err(format!("unresolved executor property {}", path[0])),
        Type::Generic(reason) | Type::Gap(reason) => Err(reason.to_string()),
        Type::Name(name) => {
            let target = module
                .names
                .get(name)
                .ok_or_else(|| format!("unresolved type {name}"))?;
            prove(target, path, file, module, resolve, lookup, budget)
        }
        Type::Import(source, name) => {
            let missing = || format!("unresolved type {name} from {source}");
            let (target, configured) = resolve(source, name, file).ok_or_else(missing)?;
            if configured {
                return prove(&Type::Executor, path, file, module, resolve, lookup, budget);
            }
            let imported = lookup(&target).ok_or_else(missing)?;
            let local = imported.exports.get(name).ok_or_else(missing)?;
            let value = imported.names.get(local).ok_or_else(missing)?;
            prove(value, path, &target, imported, resolve, lookup, budget)
        }
        Type::Object(fields, indexed, bases) => {
            let (key, rest) = path
                .split_first()
                .ok_or("object is not a configured executor")?;
            if !fields.contains_key(key)
                && bases
                    .iter()
                    .any(|base| prove(base, path, file, module, resolve, lookup, budget).is_ok())
            {
                return Ok(());
            }
            let field = fields.get(key).ok_or_else(|| {
                if *indexed {
                    format!("property {key} supplied only by index signature")
                } else {
                    format!("missing property {key}")
                }
            })?;
            prove(field, rest, file, module, resolve, lookup, budget)
                .map_err(|reason| format!("{key}: {reason}"))
        }
        Type::Union(members) => members.iter().try_for_each(|member| {
            prove(member, path, file, module, resolve, lookup, budget)
                .map_err(|reason| format!("non-executor union member: {reason}"))
        }),
    }
}
