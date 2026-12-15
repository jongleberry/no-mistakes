use super::PolicySourceParser;
use no_mistakes_rule_kernel::paths::normalize_path;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod expression;
mod module;
mod mutations;

#[derive(Clone, Debug)]
pub struct Value {
    pub kind: Kind,
    pub file: PathBuf,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub enum Kind {
    Literal(serde_json::Value),
    Object(BTreeMap<String, Value>, bool),
    Array(Vec<Value>),
    OneOf(Vec<Value>),
    Unknown,
    // An exclude path that inherits the enclosing literal, or stays omitted.
    Omitted,
}

impl Value {
    pub fn property(&self, name: &str) -> Option<Self> {
        match &self.kind {
            Kind::Object(properties, opaque) => properties
                .get(name)
                .cloned()
                .or_else(|| opaque.then(|| self.unknown())),
            _ => Some(self.unknown()),
        }
    }
    pub fn unknown(&self) -> Self {
        Self {
            kind: Kind::Unknown,
            ..self.clone()
        }
    }
    pub fn literal(&self) -> Option<&serde_json::Value> {
        match &self.kind {
            Kind::Literal(value) => Some(value),
            _ => None,
        }
    }
}

pub struct Reader<'a, P: PolicySourceParser> {
    parser: &'a P,
    allowed: BTreeSet<PathBuf>,
    modules: BTreeMap<PathBuf, Module>,
    visiting: BTreeSet<PathBuf>,
}

impl<'a, P: PolicySourceParser> Reader<'a, P> {
    pub fn new(parser: &'a P, paths: BTreeSet<PathBuf>) -> Self {
        Self {
            parser,
            allowed: paths,
            modules: BTreeMap::new(),
            visiting: BTreeSet::new(),
        }
    }
    pub fn read(&mut self, path: &Path) -> Value {
        self.module(path)
            .exports
            .get("default")
            .cloned()
            .unwrap_or(Value {
                kind: Kind::Unknown,
                file: path.to_path_buf(),
                line: 1,
            })
    }
    fn module(&mut self, path: &Path) -> Module {
        if let Some(module) = self.modules.get(path) {
            return module.clone();
        }
        if !self.allowed.contains(path) || !self.visiting.insert(path.to_path_buf()) {
            return Module::default();
        }
        let result = self
            .parser
            .read_lossy(path)
            .and_then(|source| {
                self.parser
                    .with_parsed_program(path, source, |program, source| {
                        module::parse(self, path, source, program)
                    })
            })
            .unwrap_or_default();
        self.visiting.remove(path);
        self.modules.insert(path.to_path_buf(), result.clone());
        result
    }
    fn import(&mut self, from: &Path, specifier: &str) -> Module {
        if !specifier.starts_with('.') {
            return Module::default();
        }
        let base = normalize_path(&from.parent().unwrap_or(from).join(specifier));
        let candidate = std::iter::once(base.clone())
            .chain(
                ["ts", "mts", "cts", "js", "mjs", "cjs", "tsx", "jsx"]
                    .into_iter()
                    .flat_map(|extension| {
                        [
                            PathBuf::from(format!("{}.{extension}", base.display())),
                            base.join(format!("index.{extension}")),
                        ]
                    }),
            )
            .find(|candidate| self.allowed.contains(candidate));
        candidate.map(|path| self.module(&path)).unwrap_or_default()
    }
}

#[derive(Clone)]
struct Module {
    exports: BTreeMap<String, Value>,
    opaque: bool,
}
impl Default for Module {
    fn default() -> Self {
        Self {
            exports: BTreeMap::new(),
            opaque: true,
        }
    }
}
impl Module {
    fn namespace(&self, path: &Path, line: usize) -> Value {
        Value {
            kind: Kind::Object(self.exports.clone(), self.opaque),
            file: path.to_path_buf(),
            line,
        }
    }
}
