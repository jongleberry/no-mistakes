//! Python (psycopg_pool / asyncpg) held-client extractor using ruff_python_parser.
use super::model::ModuleIr;
use ruff_python_ast::{Expr, Stmt};
use std::collections::{BTreeMap, BTreeSet};

mod class_attrs;
mod exprs;
mod module_pools;
mod nested;
mod stmts;
mod with_stmt;

pub(super) struct PyCtx {
    line_starts: Vec<usize>,
    pub(super) modules: BTreeMap<String, String>,
    pub(super) dotted_roots: BTreeSet<String>,
    pub(super) imported_syms: BTreeMap<String, (String, String)>,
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
            dotted_roots: BTreeSet::new(),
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
            Expr::BinOp(b) => self.is_pool_annotation(&b.left) || self.is_pool_annotation(&b.right),
            Expr::Subscript(s) => self.is_pool_annotation(&s.slice),
            Expr::Tuple(t) => t.elts.iter().any(|e| self.is_pool_annotation(e)),
            _ => false,
        }
    }

    pub(super) fn external_for_module(&self, alias: &str) -> Vec<String> {
        match self.modules.get(alias) {
            Some(full) if !self.pool_mods.contains(alias) => module_variants(full),
            _ => Vec::new(),
        }
    }

    pub(super) fn external_for_symbol(&self, sym: &str) -> Vec<String> {
        match self.imported_syms.get(sym) {
            Some((module, orig)) if !matches!(module.as_str(), "psycopg_pool" | "asyncpg") => {
                let mut out = module_variants(module);
                if !module.is_empty() {
                    out.push(format!("{module}.{orig}"));
                }
                if !out.iter().any(|m| m == orig) {
                    out.push(orig.clone());
                }
                out
            }
            _ => Vec::new(),
        }
    }
}

fn module_variants(full: &str) -> Vec<String> {
    if full.is_empty() {
        return Vec::new();
    }
    let mut out = vec![full.to_owned()];
    if let Some(first) = full.split('.').next().filter(|&f| f != full) {
        out.push(first.to_owned());
    }
    if let Some(last) = full
        .rsplit('.')
        .next()
        .filter(|&l| !out.iter().any(|m| m == l))
    {
        out.push(last.to_owned());
    }
    out
}

pub(super) fn extract(source: &str) -> Result<ModuleIr, String> {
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
                    if alias.asname.is_none() {
                        if let Some((root, _)) = full.split_once('.') {
                            ctx.dotted_roots.insert(root.to_owned());
                        }
                    }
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
    class_attrs::collect_funcs(suite, &[], &ctx, &mut funcs);
    let init = module_pools::collect_module_init(suite, &funcs, &ctx);
    Ok(ModuleIr { init, funcs })
}
