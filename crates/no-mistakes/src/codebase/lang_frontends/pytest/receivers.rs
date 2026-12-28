use super::names::Names;
use super::{resolve, LangFactMap};
use ruff_python_ast::{Expr, Stmt, StmtClassDef, StmtFunctionDef};
use ruff_text_size::Ranged;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub(in crate::codebase::lang_frontends) struct Providers {
    pub returns: BTreeMap<String, u32>,
    pub methods: BTreeMap<String, String>,
    pub classes: BTreeMap<String, Setup>,
}

#[derive(Debug, Default)]
pub(in crate::codebase::lang_frontends) struct Setup {
    pub attributes: BTreeMap<String, u32>,
    pub bases: Vec<String>,
}

pub(super) fn setup(function: &StmtFunctionDef) -> bool {
    matches!(
        function.name.as_str(),
        "setup_method" | "setUp" | "setup_class"
    )
}

impl Providers {
    pub(super) fn fixture(&mut self, name: &str, function: &StmtFunctionDef) {
        for stmt in &function.body {
            let value = match stmt {
                Stmt::Return(r) => r.value.as_deref(),
                Stmt::Expr(e) => match e.value.as_ref() {
                    Expr::Yield(y) => y.value.as_deref(),
                    _ => None,
                },
                _ => None,
            };
            if value.is_some() {
                self.returns.insert(name.to_owned(), stmt.start().to_u32());
            }
        }
    }

    pub(super) fn class(&mut self, class: &StmtClassDef, names: &Names) {
        let mut info = Setup::default();
        if let Some(args) = &class.arguments {
            for base in &args.args {
                if let Expr::Name(name) = base {
                    info.bases.push(name.id.to_string());
                }
            }
        }
        for stmt in &class.body {
            let Stmt::FunctionDef(method) = stmt else {
                continue;
            };
            let Some(first) = method.parameters.args.first() else {
                continue;
            };
            let receiver = &first.parameter.name;
            self.methods.insert(
                format!("<parameter:{}>", receiver.range.start().to_u32()),
                class.name.to_string(),
            );
            if !setup(method) && names.declared(method).is_none() {
                continue;
            }
            for stmt in &method.body {
                let targets = match stmt {
                    Stmt::Assign(a) => a.targets.as_slice(),
                    Stmt::AnnAssign(a) if a.value.is_some() => {
                        std::slice::from_ref(a.target.as_ref())
                    }
                    _ => continue,
                };
                for target in targets {
                    let Expr::Attribute(attr) = target else {
                        continue;
                    };
                    if matches!(attr.value.as_ref(), Expr::Name(n) if n.id.as_str() == receiver.as_str())
                    {
                        info.attributes
                            .insert(attr.attr.to_string(), stmt.start().to_u32());
                    }
                }
            }
        }
        self.classes.insert(class.name.to_string(), info);
    }
}

pub(in crate::codebase::lang_frontends) fn fixture_provider(
    name: &str,
    offset: u32,
    imported: impl Fn(&Path) -> Option<(PathBuf, String)>,
    path: &Path,
    files: &resolve::Files,
    facts: &LangFactMap,
) -> Option<(PathBuf, String)> {
    let test = facts.files.get(path)?;
    std::iter::once(path.to_owned())
        .chain(path.ancestors().skip(1).map(|dir| dir.join("conftest.py")))
        .find_map(|provider| {
            let file = files.get(&provider)?;
            if provider == path && file.extensions.contains(&offset)
                || facts.files.get(&provider)?.package != test.package
            {
                return None;
            }
            if file.module.definitions.contains_key(name) {
                return Some((provider, name.to_owned()));
            }
            file.imported.get(name)?;
            let (path, original) = imported(&provider)?;
            files
                .get(&path)?
                .module
                .definitions
                .contains_key(&original)
                .then_some((path, original))
        })
}
