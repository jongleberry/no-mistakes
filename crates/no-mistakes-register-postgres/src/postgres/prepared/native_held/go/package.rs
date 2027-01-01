//! The Go files of one directory. Files with the same `package` clause share types and variables.
use super::super::model::{BindingKind, ModuleIr, StmtIr};
use super::decls;
use super::structs::{self, StructDecl};
use super::{handoffs, types, GoCtx};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use tree_sitter::{Node, Parser, Tree};

#[derive(Clone, Copy)]
pub(super) struct Field {
    pub(super) kind: BindingKind,
    pub(super) begin: Option<BindingKind>,
}

pub(super) type StructFields = BTreeMap<String, Vec<(String, Field)>>;

struct GoFile<'a> {
    root: Node<'a>,
    ctx: GoCtx<'a>,
    package: &'a str,
    structs: Vec<StructDecl>,
}

/// Returns one module for each source, in the same order.
pub(in super::super) fn extract_dir(sources: &[&str]) -> Vec<Result<ModuleIr, String>> {
    let trees: Vec<_> = sources.iter().map(|source| parse(source)).collect();
    let mut files: Vec<_> = trees
        .iter()
        .zip(sources)
        .map(|(tree, source)| GoFile::read(tree.as_ref().map_err(Clone::clone)?, source))
        .collect();
    let mut packages: BTreeMap<&str, Vec<&mut GoFile<'_>>> = BTreeMap::new();
    for file in files
        .iter_mut()
        .filter_map(|file| file.as_mut().ok()?.as_mut())
    {
        packages.entry(file.package).or_default().push(file);
    }
    let vars: BTreeMap<&str, BTreeMap<String, StmtIr>> = packages
        .into_iter()
        .map(|(name, mut files)| (name, share_declarations(&mut files)))
        .collect();
    files
        .into_iter()
        .map(|file| Ok(file?.map_or_else(ModuleIr::default, |file| file.lower(&vars))))
        .collect()
}

fn parse(source: &str) -> Result<Tree, String> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_go::LANGUAGE.into())
        .map_err(|e| format!("Could not initialize Go parser: {e}"))?;
    parser
        .parse(source, None)
        .ok_or_else(|| "Could not parse Go source".to_owned())
}

impl<'a> GoFile<'a> {
    /// `None` stands for a file that does not parse and imports no driver.
    fn read(tree: &'a Tree, source: &'a str) -> Result<Option<Self>, String> {
        let root = tree.root_node();
        let mut ctx = GoCtx::new(source);
        types::collect_imports(root, &mut ctx);
        if root.has_error() {
            return if ctx.imports_driver() {
                Err("Could not parse Go source".to_owned())
            } else {
                Ok(None)
            };
        }
        let mut cursor = root.walk();
        let package = root
            .named_children(&mut cursor)
            .find(|child| child.kind() == "package_clause")
            .and_then(|clause| clause.named_child(0))
            .map_or("", |name| ctx.text(name));
        let structs = structs::collect_structs(root, &ctx);
        Ok(Some(Self {
            root,
            ctx,
            package,
            structs,
        }))
    }

    fn lower(self, vars: &BTreeMap<&str, BTreeMap<String, StmtIr>>) -> ModuleIr {
        // Only what the file names, because each function starts from a copy of this state.
        let names = identifiers(self.root, &self.ctx);
        let is_named = |path: &str| path.split('.').all(|part| names.contains(part));
        let mut init = Vec::new();
        for (_, stmt) in vars[self.package].iter().filter(|(path, _)| is_named(path)) {
            init.push(stmt.clone());
        }
        init.extend(decls::collect_package_vars(self.root, &self.ctx));
        super::extract_module(self.root, self.ctx, init)
    }
}

/// Gives each file the structs of the package and returns the package variables.
fn share_declarations(files: &mut [&mut GoFile<'_>]) -> BTreeMap<String, StmtIr> {
    let all = || files.iter().flat_map(|file| &file.structs);
    let mut concrete: BTreeSet<String> = all().map(|decl| decl.name.clone()).collect();
    for decl in all().filter(|decl| decl.has_unknown_embedding) {
        concrete.remove(&decl.name);
    }
    let concrete = Rc::new(concrete);
    let mut results = BTreeMap::new();
    for file in files.iter_mut() {
        file.ctx.concrete_structs = Rc::clone(&concrete);
        super::receivers::collect_results(file.root, &mut file.ctx, &mut results);
    }
    let results = Rc::new(results);
    let mut merged: BTreeMap<String, BTreeMap<String, Field>> = BTreeMap::new();
    for file in files.iter_mut() {
        file.ctx.begin_results = Rc::clone(&results);
        // A field has the type that its own file imports.
        file.ctx.structs = structs::classify_fields(&file.structs, &file.ctx);
        for (name, fields) in &file.ctx.structs {
            let known = merged.entry(name.clone()).or_default();
            for (field, kind) in fields {
                known
                    .entry(field.clone())
                    .and_modify(|other| {
                        other.kind = merge_kinds(other.kind, kind.kind);
                        if other.begin != kind.begin {
                            other.begin = Some(BindingKind::Unknown);
                        }
                    })
                    .or_insert(*kind);
            }
        }
    }
    let merged: StructFields = merged
        .into_iter()
        .map(|(name, fields)| (name, fields.into_iter().collect()))
        .collect();
    let merged = Rc::new(merged);
    let sources: Vec<_> = files.iter().map(|file| (file.root, &file.ctx)).collect();
    let handoffs = handoffs::collect(&sources);
    let mut vars = BTreeMap::new();
    for file in files.iter_mut() {
        file.ctx.handoffs = Rc::clone(&handoffs);
        file.ctx.package_structs = Rc::clone(&merged);
        for stmt in decls::collect_package_vars(file.root, &file.ctx) {
            add_var(stmt, &mut vars);
        }
    }
    vars
}

/// Files with different build tags can declare one name twice. A pool in one build is a pool.
fn merge_kinds(left: BindingKind, right: BindingKind) -> BindingKind {
    match (left, right) {
        (BindingKind::Pool, _) | (_, BindingKind::Pool) => BindingKind::Pool,
        (BindingKind::NonPool, BindingKind::NonPool) => BindingKind::NonPool,
        _ => BindingKind::Unknown,
    }
}

fn add_var(stmt: StmtIr, vars: &mut BTreeMap<String, StmtIr>) {
    let rank = |stmt: &StmtIr| match stmt {
        StmtIr::NewPool { .. } | StmtIr::OpaquePool { .. } => 2,
        StmtIr::NonPool { .. } => 0,
        _ => 1,
    };
    let (StmtIr::NewPool { binding }
    | StmtIr::OpaquePool { binding }
    | StmtIr::GoBeginReceiver { binding, .. }
    | StmtIr::NonPool { binding }
    | StmtIr::Clobber { binding }) = &stmt
    else {
        return;
    };
    if vars
        .get(binding)
        .is_none_or(|known| rank(known) < rank(&stmt))
    {
        vars.insert(binding.clone(), stmt);
    }
}

fn identifiers<'a>(root: Node<'a>, ctx: &GoCtx<'a>) -> BTreeSet<&'a str> {
    let mut names = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if matches!(node.kind(), "identifier" | "field_identifier") {
            names.insert(ctx.text(node));
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    names
}
