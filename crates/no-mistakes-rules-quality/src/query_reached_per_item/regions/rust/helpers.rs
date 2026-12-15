use syn::visit::{self, Visit};
use syn::{Expr, Pat, PatIdent};

pub(super) fn pat_names(pat: &Pat) -> Vec<String> {
    let mut collector = PatNames::default();
    collector.visit_pat(pat);
    collector.names
}

#[derive(Default)]
struct PatNames {
    names: Vec<String>,
}

impl<'ast> Visit<'ast> for PatNames {
    fn visit_pat_ident(&mut self, node: &'ast PatIdent) {
        self.names.push(node.ident.to_string());
        visit::visit_pat_ident(self, node);
    }
}

pub(super) fn unwrap_parens(mut expr: &Expr) -> &Expr {
    while let Expr::Paren(inner) = expr {
        expr = &inner.expr;
    }
    expr
}

pub(super) fn await_operand(mut expr: &Expr) -> &Expr {
    loop {
        expr = unwrap_parens(expr);
        // Statements can introduce bindings or effects, and labels allow early exits.
        match expr {
            Expr::Block(block) if block.label.is_none() => match block.block.stmts.as_slice() {
                [syn::Stmt::Expr(tail, None)] => expr = tail,
                _ => return expr,
            },
            _ => return expr,
        }
    }
}

pub(super) fn expr_callee(expr: &Expr) -> Option<String> {
    match unwrap_parens(expr) {
        Expr::Path(path) => Some(
            path.path
                .segments
                .iter()
                .map(|seg| seg.ident.to_string())
                .collect::<Vec<_>>()
                .join("::"),
        ),
        Expr::Field(field) => match &field.member {
            syn::Member::Named(ident) => Some(format!("{}.{ident}", expr_callee(&field.base)?)),
            syn::Member::Unnamed(_) => None,
        },
        _ => None,
    }
}

pub(super) fn local_bindings(block: &syn::Block) -> Vec<String> {
    let mut collector = Bindings::default();
    for stmt in &block.stmts {
        if let syn::Stmt::Item(item) = stmt {
            collector.visit_item(item);
        }
    }
    collector.0
}

#[derive(Default)]
struct Bindings(Vec<String>);

impl<'ast> Visit<'ast> for Bindings {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        match item {
            syn::Item::Fn(function) => self.0.push(function.sig.ident.to_string()),
            syn::Item::Use(import) => use_bindings(&import.tree, &mut self.0),
            syn::Item::Struct(item) if !matches!(item.fields, syn::Fields::Named(_)) => {
                self.0.push(item.ident.to_string());
            }
            _ => {}
        }
    }
}

pub(super) fn use_bindings(tree: &syn::UseTree, names: &mut Vec<String>) {
    match tree {
        syn::UseTree::Path(path) => use_bindings(&path.tree, names),
        syn::UseTree::Name(name) => names.push(name.ident.to_string()),
        syn::UseTree::Rename(rename) => names.push(rename.rename.to_string()),
        syn::UseTree::Glob(_) => names.push("*".to_owned()),
        syn::UseTree::Group(group) => {
            for item in &group.items {
                use_bindings(item, names);
            }
        }
    }
}

pub(super) fn function_values(file: &syn::File) -> std::collections::HashSet<String> {
    let mut names = FunctionValues::default();
    names.visit_file(file);
    names.0
}

#[derive(Default)]
struct FunctionValues(std::collections::HashSet<String>);

impl<'ast> Visit<'ast> for FunctionValues {
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.0.insert(node.sig.ident.to_string());
        visit::visit_item_fn(self, node);
    }
}
