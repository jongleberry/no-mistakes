//! Only paths anchored at the source file have a known base independently
//! of the directory from which Python starts.
use crate::codebase::ts_resolver::normalize_path;
use ruff_python_ast::visitor::{walk_expr, walk_parameter, walk_stmt, Visitor};
use ruff_python_ast::{Expr, ExprCall, ExprContext, ModModule, Operator, Parameter, Stmt};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) fn extract(file: &Path, tree: &ModModule) -> Vec<PathBuf> {
    let mut reads = Reads {
        file,
        imports: BTreeMap::new(),
        files: Vec::new(),
    };
    reads.visit_body(&tree.body);
    reads.files
}

struct Reads<'a> {
    file: &'a Path,
    imports: BTreeMap<String, String>,
    files: Vec<PathBuf>,
}

impl<'a> Visitor<'a> for Reads<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Import(import) => {
                for alias in &import.names {
                    let name = alias.name.as_str();
                    let top = name.split('.').next().unwrap_or(name);
                    let (local, target) = alias
                        .asname
                        .as_ref()
                        .map_or((top, top), |n| (n.as_str(), name));
                    self.imports.insert(local.into(), target.into());
                }
            }
            Stmt::ImportFrom(import) => {
                for alias in &import.names {
                    let local = alias.asname.as_ref().unwrap_or(&alias.name);
                    if let Some(module) = import.module.as_ref().filter(|_| import.level == 0) {
                        self.imports
                            .insert(local.to_string(), format!("{module}.{}", alias.name));
                    } else {
                        self.hide(local.as_str());
                    }
                }
            }
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => {
                if let Stmt::FunctionDef(f) = stmt {
                    self.hide(f.name.as_str());
                } else if let Stmt::ClassDef(c) = stmt {
                    self.hide(c.name.as_str());
                }
                let outer = self.imports.clone();
                walk_stmt(self, stmt);
                self.imports = outer;
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn visit_parameter(&mut self, parameter: &'a Parameter) {
        walk_parameter(self, parameter);
        self.hide(parameter.name.as_str());
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if matches!(expr, Expr::Lambda(_)) {
            let outer = self.imports.clone();
            walk_expr(self, expr);
            self.imports = outer;
            return;
        }
        if let Expr::Name(name) = expr {
            if matches!(name.ctx, ExprContext::Store | ExprContext::Del) {
                self.hide(name.id.as_str());
            }
        }
        if let Expr::Call(call) = expr {
            if let Some(path) = self.read(call) {
                self.files.push(normalize_path(&path));
            }
        }
        walk_expr(self, expr);
    }
}

impl Reads<'_> {
    fn hide(&mut self, name: &str) {
        if name == "open" || name == "__file__" {
            self.imports.insert(name.into(), String::new());
        } else {
            self.imports.remove(name);
        }
    }

    fn named(&self, expr: &Expr, target: &str) -> bool {
        match expr {
            Expr::Name(n) => self
                .imports
                .get(n.id.as_str())
                .is_some_and(|name| name == target),
            Expr::Attribute(a) => target.rsplit_once('.').is_some_and(|(base, field)| {
                a.attr.as_str() == field && self.named(&a.value, base)
            }),
            _ => false,
        }
    }

    fn read(&self, call: &ExprCall) -> Option<PathBuf> {
        let args = &call.arguments;
        if matches!(call.func.as_ref(), Expr::Name(n) if n.id.as_str() == "open" && !self.imports.contains_key("open"))
        {
            if let Some(mode) = args.find_argument_value("mode", 1) {
                let Expr::StringLiteral(mode) = mode else {
                    return None;
                };
                let mode = mode.value.to_str();
                if !mode.contains(['r', '+']) {
                    return None;
                }
            }
            return self.path(args.find_argument_value("file", 0)?);
        }
        let Expr::Attribute(method) = call.func.as_ref() else {
            return None;
        };
        matches!(method.attr.as_str(), "read_text" | "read_bytes")
            .then(|| self.path(&method.value))?
    }

    fn path(&self, expr: &Expr) -> Option<PathBuf> {
        match expr {
            Expr::Attribute(a) if a.attr.as_str() == "parent" => {
                self.path(&a.value)?.parent().map(Path::to_owned)
            }
            Expr::BinOp(op) if op.op == Operator::Div => join(self.path(&op.left)?, &op.right),
            Expr::Call(call) => {
                let args = call.arguments.args.as_ref();
                if let Expr::Attribute(a) = call.func.as_ref() {
                    if a.attr.as_str() == "resolve" {
                        return self.path(&a.value);
                    }
                    if a.attr.as_str() == "with_name" {
                        let [Expr::StringLiteral(name)] = args else {
                            return None;
                        };
                        let name = Path::new(name.value.to_str());
                        if name.file_name() == Some(name.as_os_str()) {
                            return Some(self.path(&a.value)?.with_file_name(name));
                        }
                    }
                    if a.attr.as_str() == "joinpath" {
                        return args.iter().try_fold(self.path(&a.value)?, join);
                    }
                }
                let (first, rest) = args.split_first()?;
                if self.named(&call.func, "os.path.join") {
                    return rest.iter().try_fold(self.path(first)?, join);
                }
                if matches!(first, Expr::Name(n) if n.id.as_str() == "__file__" && !self.imports.contains_key("__file__"))
                    && rest.is_empty()
                {
                    if self.named(&call.func, "pathlib.Path") {
                        return Some(self.file.to_owned());
                    }
                    if self.named(&call.func, "os.path.dirname") {
                        return self.file.parent().map(Path::to_owned);
                    }
                }
                None
            }
            _ => None,
        }
    }
}

fn join(base: PathBuf, expr: &Expr) -> Option<PathBuf> {
    let Expr::StringLiteral(s) = expr else {
        return None;
    };
    let part = Path::new(s.value.to_str());
    part.is_relative().then(|| base.join(part))
}
