//! Owned receiver annotations survive the AST pass. Only named imports need
//! the request's resolver, and every union branch must prove the same path.
use super::EmbeddedSqlOptions;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
mod declared;
mod infer;
mod prove;
mod syntax;
mod types;
pub(crate) use infer::Derived;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Type {
    /// A configured executor type, with the module and name it was imported by.
    Executor(String, String),
    Name(String),
    Import(String, String),
    Object(BTreeMap<String, Type>, bool, Vec<Type>),
    Union(Vec<Type>),
    Intersection(Vec<Type>),
    Promise(Box<Type>),
    /// The declared return types of one method, one per overload.
    Method(Vec<Type>),
    /// The result of calling `base.method()`, awaited or not.
    Call(Box<Type>, String, bool),
    Generic(&'static str),
    Gap(&'static str),
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Module {
    names: BTreeMap<String, Type>,
    exports: BTreeMap<String, String>,
    stars: Vec<String>,
    /// Local declarations that are configured executor types, set only for the
    /// configured package's own declaration files.
    executors: std::collections::BTreeSet<String>,
}

#[derive(Default, Debug)]
pub(crate) struct Parameters {
    pub module: Module,
    annotations: BTreeMap<u32, Type>,
    pub shadows: Vec<(String, oxc_span::Span)>,
    pub derived: Derived,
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
    pub(crate) choices: BTreeMap<u32, Choice>,
    pub forwarded_factories: std::collections::BTreeSet<u32>,
    pub requests: BTreeMap<u32, Request>,
    pub proven: std::collections::BTreeSet<u32>,
}

impl Request {
    pub(crate) fn requires_strict_proof(&self) -> bool {
        matches!(self.0, Type::Union(_) | Type::Generic(_))
    }

    pub fn prove(
        &self,
        file: &Path,
        module: &Module,
        resolve: &impl Fn(&str, &str, &Path) -> Option<(PathBuf, bool)>,
        lookup: &impl Fn(&Path) -> Option<Module>,
    ) -> Result<(), String> {
        let env = prove::Env::new(resolve, lookup);
        prove::prove(&env, &self.0, &self.1, file, module)
    }
}

/// Owners within a group are alternatives. Every callable arm needs a proof.
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub evidence: bool,
    pub gap: Option<&'static str>,
    pub groups: BTreeMap<Vec<u32>, &'static str>,
}

impl Choice {
    pub fn known(gap: Option<&'static str>) -> Self {
        Self {
            evidence: true,
            gap,
            ..Self::default()
        }
    }

    pub fn relative(owners: Vec<u32>) -> Self {
        Self {
            groups: BTreeMap::from([(owners, "unresolved relative executor")]),
            ..Self::default()
        }
    }
}
