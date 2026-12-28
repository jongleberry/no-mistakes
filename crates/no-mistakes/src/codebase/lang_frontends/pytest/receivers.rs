use super::names::Names;
use super::{resolve, LangFactMap};
use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_python_ast::{Expr, Stmt, StmtClassDef, StmtFunctionDef};
use ruff_text_size::Ranged;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub(in crate::codebase::lang_frontends) struct Providers {
    pub returns: BTreeMap<String, Vec<u32>>,
    pub methods: BTreeMap<String, String>,
    pub classes: BTreeMap<String, Class>,
    pub parameters: BTreeMap<u32, String>,
    pub extensions: std::collections::BTreeSet<u32>,
}

#[derive(Debug, Default)]
pub(in crate::codebase::lang_frontends) struct Class {
    pub attributes: BTreeMap<String, Vec<u32>>,
    pub returns: BTreeMap<String, Vec<u32>>,
    pub bases: Vec<String>,
}

struct Values<'a> {
    returns: &'a mut Vec<u32>,
    instance: Option<(&'a str, &'a mut BTreeMap<String, Vec<u32>>)>,
}

impl<'a> Visitor<'a> for Values<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let targets = match stmt {
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => return,
            Stmt::Return(_) => {
                self.returns.push(stmt.start().to_u32());
                return;
            }
            Stmt::Expr(e) if e.value.is_yield_expr() => {
                self.returns.push(stmt.start().to_u32());
                return;
            }
            Stmt::Assign(a) => a.targets.as_slice(),
            Stmt::AnnAssign(a) if a.value.is_some() => std::slice::from_ref(a.target.as_ref()),
            _ => return walk_stmt(self, stmt),
        };
        let Some((receiver, attributes)) = &mut self.instance else {
            return;
        };
        for target in targets {
            let Expr::Attribute(attr) = target else {
                continue;
            };
            if matches!(attr.value.as_ref(), Expr::Name(n) if n.id.as_str() == *receiver) {
                attributes
                    .entry(attr.attr.to_string())
                    .or_default()
                    .push(stmt.start().to_u32());
            }
        }
    }
}

impl Providers {
    pub(super) fn fixture(&mut self, name: &str, function: &StmtFunctionDef) {
        Values {
            returns: self.returns.entry(name.to_owned()).or_default(),
            instance: None,
        }
        .visit_body(&function.body);
    }

    pub(super) fn class(&mut self, class: &StmtClassDef, names: &Names) {
        let mut info = Class::default();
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
            let fixture = names.declared(method).and_then(|d| d.name);
            for arg in method.parameters.iter_non_variadic_params() {
                let offset = arg.name().start().to_u32();
                self.parameters.insert(offset, class.name.to_string());
                if fixture.as_deref() == Some(arg.name().as_str()) {
                    self.extensions.insert(offset);
                }
            }
            let first = method.parameters.args.first().map(|p| &p.parameter.name);
            if let Some(receiver) = first {
                self.methods.insert(
                    format!("<parameter:{}>", receiver.start().to_u32()),
                    class.name.to_string(),
                );
            }
            if let Some(name) = fixture {
                Values {
                    returns: info.returns.entry(name).or_default(),
                    instance: first.map(|r| (r.as_str(), &mut info.attributes)),
                }
                .visit_body(&method.body);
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
