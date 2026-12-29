use ruff_python_ast::visitor::{walk_expr, walk_stmt, Visitor};
use ruff_python_ast::{Expr, Stmt, StmtClassDef, StmtFunctionDef};
use ruff_text_size::Ranged;
use std::collections::BTreeMap;

use super::python_symbol_types::{PythonClass, PythonMemberCall, PythonSymbols};
#[derive(Default)]
struct Scope {
    writes: BTreeMap<String, Vec<(u32, Option<String>)>>,
}

struct Reader<'a> {
    symbols: PythonSymbols,
    scopes: Vec<Scope>,
    classes: Vec<String>,
    newlines: &'a [usize],
}

impl Reader<'_> {
    fn bind(&mut self, name: &str, owner: Option<String>, offset: u32) {
        let scope = self.scopes.last_mut().expect("module scope");
        scope
            .writes
            .entry(name.to_owned())
            .or_default()
            .push((offset, owner));
    }

    fn lookup(&self, name: &str, offset: u32) -> Option<String> {
        for scope in self.scopes.iter().rev() {
            if let Some(writes) = scope.writes.get(name) {
                let write = writes.iter().rev().find(|(at, _)| *at <= offset);
                return write.and_then(|(_, owner)| owner.clone());
            }
        }
        None
    }

    fn line(&self, offset: u32) -> u32 {
        (self.newlines.partition_point(|end| *end < offset as usize) + 1) as u32
    }

    fn receiver_type(&self, expr: &Expr, offset: u32) -> Option<String> {
        match expr {
            Expr::Name(name) if name.id.as_str() == "self" => self.classes.last().cloned(),
            Expr::Name(name) => self.lookup(name.id.as_str(), offset),
            Expr::Call(call) => dotted(&call.func),
            _ => None,
        }
    }

    fn call(&mut self, call: &ruff_python_ast::ExprCall) {
        let Expr::Attribute(attr) = call.func.as_ref() else {
            return;
        };
        let offset = call.start().to_u32();
        self.symbols.member_calls.push(PythonMemberCall {
            member: attr.attr.to_string(),
            line: self.line(offset),
            owner: self.receiver_type(&attr.value, offset),
        });
    }

    fn class(&mut self, class: &StmtClassDef) {
        let mut info = PythonClass {
            name: class.name.to_string(),
            ..PythonClass::default()
        };
        if let Some(arguments) = &class.arguments {
            info.bases = arguments.args.iter().filter_map(dotted).collect();
        }
        for stmt in &class.body {
            if let Stmt::FunctionDef(method) = stmt {
                info.methods.insert(method.name.to_string());
            }
        }
        self.symbols.classes.push(info);
        self.classes.push(class.name.to_string());
        self.scopes.push(Scope::default());
        for stmt in &class.body {
            self.visit_stmt(stmt);
        }
        self.scopes.pop();
        self.classes.pop();
    }

    fn function(&mut self, function: &StmtFunctionDef) {
        self.scopes.push(Scope::default());
        for parameter in &function.parameters {
            let owner = parameter.annotation().and_then(type_name);
            self.bind(
                parameter.name().as_str(),
                owner,
                parameter.name().start().to_u32(),
            );
        }
        for stmt in &function.body {
            self.visit_stmt(stmt);
        }
        self.scopes.pop();
    }
}

impl<'a> Visitor<'a> for Reader<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ClassDef(class) => self.class(class),
            Stmt::FunctionDef(function) => self.function(function),
            Stmt::Assign(assign) => {
                if let [Expr::Name(target)] = assign.targets.as_slice() {
                    let owner = match assign.value.as_ref() {
                        Expr::Call(call) => dotted(&call.func),
                        _ => None,
                    };
                    self.bind(target.id.as_str(), owner, stmt.start().to_u32());
                }
                walk_stmt(self, stmt);
            }
            Stmt::AnnAssign(assign) => {
                if let Expr::Name(target) = assign.target.as_ref() {
                    let owner = type_name(&assign.annotation).or_else(|| {
                        assign.value.as_deref().and_then(|value| match value {
                            Expr::Call(call) => dotted(&call.func),
                            _ => None,
                        })
                    });
                    self.bind(target.id.as_str(), owner, stmt.start().to_u32());
                }
                walk_stmt(self, stmt);
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr {
            self.call(call);
        }
        walk_expr(self, expr);
    }
}

fn type_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::StringLiteral(literal) => {
            let mut parts = literal.value.iter();
            let value = parts.next()?.as_str();
            if parts.next().is_none() && valid_type_name(value) {
                Some(value.to_owned())
            } else {
                None
            }
        }
        _ => dotted(expr),
    }
}

fn valid_type_name(value: &str) -> bool {
    !value.is_empty()
        && value.split('.').all(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .is_some_and(|first| first == '_' || first.is_ascii_alphabetic())
                && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
        })
}

pub(crate) fn dotted(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Name(name) => Some(name.id.to_string()),
        Expr::Attribute(attr) => Some(format!("{}.{}", dotted(&attr.value)?, attr.attr)),
        _ => None,
    }
}

pub(crate) fn read(tree: &ruff_python_ast::ModModule, source: &str) -> PythonSymbols {
    let newlines: Vec<_> = source.match_indices('\n').map(|(at, _)| at).collect();
    let mut reader = Reader {
        symbols: PythonSymbols::default(),
        scopes: vec![Scope::default()],
        classes: Vec::new(),
        newlines: &newlines,
    };
    reader.visit_body(&tree.body);
    reader
        .symbols
        .member_calls
        .sort_by(|left, right| (left.line, &left.member).cmp(&(right.line, &right.member)));
    reader.symbols
}
