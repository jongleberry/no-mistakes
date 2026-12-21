//! Python (psycopg_pool / asyncpg) held-client extractor using ruff_python_parser.
use super::model::FuncIr;
use ruff_python_ast::{Expr, Stmt};
use std::collections::{BTreeMap, BTreeSet};

mod exprs;
mod nested;
mod stmts;

pub(super) struct PyCtx {
    line_starts: Vec<usize>,
    modules: BTreeMap<String, String>,
    imported_syms: BTreeMap<String, (String, String)>,
    pub(super) pool_ctors: BTreeSet<String>,
    pub(super) pool_mods: BTreeSet<String>,
}

impl PyCtx {
    fn new(src: &str) -> Self {
        let mut line_starts = vec![0];
        for (idx, b) in src.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(idx + 1);
            }
        }
        Self {
            line_starts,
            modules: BTreeMap::new(),
            imported_syms: BTreeMap::new(),
            pool_ctors: BTreeSet::new(),
            pool_mods: BTreeSet::new(),
        }
    }

    pub(super) fn line(&self, offset: usize) -> usize {
        self.line_starts.partition_point(|&start| start <= offset)
    }

    pub(super) fn is_pool_annotation(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Name(n) => {
                self.pool_ctors.contains(n.id.as_str())
                    || matches!(n.id.as_str(), "ConnectionPool" | "AsyncConnectionPool")
            }
            Expr::Attribute(a) => {
                if let Expr::Name(base) = &*a.value {
                    (self.pool_mods.contains(base.id.as_str())
                        || matches!(base.id.as_str(), "psycopg_pool" | "asyncpg"))
                        && matches!(
                            a.attr.as_str(),
                            "ConnectionPool" | "AsyncConnectionPool" | "Pool"
                        )
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    pub(super) fn external_for_module(&self, alias: &str) -> Vec<String> {
        let Some(full) = self.modules.get(alias) else {
            return Vec::new();
        };
        if self.pool_mods.contains(alias) {
            return Vec::new();
        }
        let mut out = vec![full.clone()];
        if let Some(last) = full.rsplit('.').next() {
            if last != full {
                out.push(last.to_owned());
            }
        }
        out
    }

    pub(super) fn external_for_symbol(&self, sym: &str) -> Vec<String> {
        let Some((module, _)) = self.imported_syms.get(sym) else {
            return Vec::new();
        };
        if matches!(module.as_str(), "psycopg_pool" | "asyncpg") {
            return Vec::new();
        }
        let mut out = vec![module.clone()];
        if let Some(last) = module.rsplit('.').next() {
            if last != module {
                out.push(last.to_owned());
            }
        }
        out
    }
}

pub(super) fn extract(source: &str) -> Result<Vec<FuncIr>, String> {
    let parsed = ruff_python_parser::parse_module(source)
        .map_err(|e| format!("Could not parse Python source: {e}"))?;
    let mut ctx = PyCtx::new(source);
    let suite = &parsed.syntax().body;
    for stmt in suite {
        match stmt {
            Stmt::Import(imp) => {
                for alias in &imp.names {
                    let full = alias.name.to_string();
                    let local = alias
                        .asname
                        .as_ref()
                        .map_or_else(|| full.clone(), ToString::to_string);
                    if matches!(full.as_str(), "psycopg_pool" | "asyncpg") {
                        ctx.pool_mods.insert(local.clone());
                    }
                    ctx.modules.insert(local, full);
                }
            }
            Stmt::ImportFrom(imp) => {
                let module = imp
                    .module
                    .as_ref()
                    .map_or_else(String::new, ToString::to_string);
                for alias in &imp.names {
                    let orig = alias.name.to_string();
                    let local = alias
                        .asname
                        .as_ref()
                        .map_or_else(|| orig.clone(), ToString::to_string);
                    if (module == "psycopg_pool"
                        && matches!(orig.as_str(), "ConnectionPool" | "AsyncConnectionPool"))
                        || (module == "asyncpg" && matches!(orig.as_str(), "Pool" | "create_pool"))
                    {
                        ctx.pool_ctors.insert(local.clone());
                    }
                    ctx.imported_syms.insert(local, (module.clone(), orig));
                }
            }
            _ => {}
        }
    }
    let mut funcs = Vec::new();
    collect_funcs(suite, &ctx, &mut funcs);
    Ok(funcs)
}

fn collect_funcs(stmts: &[Stmt], ctx: &PyCtx, out: &mut Vec<FuncIr>) {
    for stmt in stmts {
        match stmt {
            Stmt::FunctionDef(f) => {
                let mut pool_params = Vec::new();
                for (idx, param) in f
                    .parameters
                    .posonlyargs
                    .iter()
                    .chain(f.parameters.args.iter())
                    .enumerate()
                {
                    if param
                        .parameter
                        .annotation
                        .as_deref()
                        .is_some_and(|a| ctx.is_pool_annotation(a))
                    {
                        pool_params.push((param.parameter.name.to_string(), Some(idx)));
                    }
                }
                for param in &f.parameters.kwonlyargs {
                    if param
                        .parameter
                        .annotation
                        .as_deref()
                        .is_some_and(|a| ctx.is_pool_annotation(a))
                    {
                        pool_params.push((param.parameter.name.to_string(), None));
                    }
                }
                let mut body = Vec::new();
                stmts::extract_stmts(&f.body, ctx, &mut body);
                out.push(FuncIr {
                    name: f.name.to_string(),
                    pool_params,
                    body,
                });
            }
            Stmt::ClassDef(c) => collect_funcs(&c.body, ctx, out),
            _ => {}
        }
    }
}
