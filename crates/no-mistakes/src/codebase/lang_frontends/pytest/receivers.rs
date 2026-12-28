use super::names::Names;
use super::{resolve, LangFactMap};
use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_python_ast::{Expr, Stmt, StmtClassDef, StmtFunctionDef};
use ruff_text_size::Ranged;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub(in crate::codebase::lang_frontends) struct Providers {
    factories: BTreeMap<String, String>,
    local_classes: BTreeMap<u32, String>,
    pub generated: BTreeMap<String, String>,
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
    // A factory call cannot prove the runtime base. Keep a returned local
    // class only as evidence for a warning on a matching receiver.
    pub(super) fn factory(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::FunctionDef(f) => {
                let Some(Stmt::Return(ret)) = f.body.last() else {
                    return;
                };
                let Some(Expr::Name(n)) = ret.value.as_deref() else {
                    return;
                };
                let mut key = n.id.to_string();
                for stmt in &f.body {
                    if let Stmt::ClassDef(class) = stmt {
                        if class.name.as_str() == n.id.as_str() {
                            let offset = class.start().to_u32();
                            key = format!("<class:{offset}>");
                            self.local_classes.insert(offset, key.clone());
                        }
                    }
                }
                self.factories.insert(f.name.to_string(), key);
            }
            Stmt::Assign(a) => {
                let (Some(Expr::Name(n)), Expr::Call(call)) = (a.targets.first(), a.value.as_ref())
                else {
                    return;
                };
                if let Expr::Name(f) = call.func.as_ref() {
                    if let Some(class) = self.factories.get(f.id.as_str()) {
                        self.generated.insert(n.id.to_string(), class.clone());
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn fixture(&mut self, name: &str, function: &StmtFunctionDef) {
        Values {
            returns: self.returns.entry(name.to_owned()).or_default(),
            instance: None,
        }
        .visit_body(&function.body);
    }

    pub(super) fn class(&mut self, class: &StmtClassDef, names: &Names) {
        let key = self
            .local_classes
            .get(&class.start().to_u32())
            .cloned()
            .unwrap_or_else(|| class.name.to_string());
        let mut info = Class::default();
        if let Some(args) = &class.arguments {
            for base in &args.args {
                if let Some(name) = super::names::dotted(base) {
                    info.bases.push(name);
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
                self.parameters.insert(offset, key.clone());
                if fixture.as_deref() == Some(arg.name().as_str()) {
                    self.extensions.insert(offset);
                }
            }
            let first = method.parameters.args.first().map(|p| &p.parameter.name);
            if let Some(receiver) = first {
                self.methods.insert(
                    format!("<parameter:{}>", receiver.start().to_u32()),
                    key.clone(),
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
        self.classes.insert(key, info);
    }
}

pub(in crate::codebase::lang_frontends) fn fixture_provider(
    name: &str,
    skip: usize,
    imported: impl Fn(&Path) -> Option<(PathBuf, String)>,
    path: &Path,
    files: &resolve::Files,
    facts: &LangFactMap,
) -> Option<(PathBuf, String)> {
    let test = facts.files.get(path)?;
    std::iter::once(path.to_owned())
        .chain(
            path.ancestors()
                .skip(1)
                .map(|dir| dir.join("conftest.py"))
                .filter(|p| p != path),
        )
        .filter_map(|provider| {
            let file = files.get(&provider)?;
            if facts.files.get(&provider)?.package != test.package {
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
        .nth(skip)
}
