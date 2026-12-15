use rustc_hash::FxHashSet;
use syn::visit::{self, Visit};
use syn::{Expr, GenericArgument, ItemStruct, ItemUse, Member, Path, PathArguments, Type, UseTree};

#[derive(Debug, Default)]
pub(super) struct RustClientContext {
    pub(super) client_type_names: FxHashSet<String>,
    pub(super) module_aliases: FxHashSet<String>,
    pub(super) struct_client_fields: FxHashSet<String>,
}

impl RustClientContext {
    pub(super) fn from_file(file: &syn::File) -> Self {
        let mut ctx = Self::default();
        ctx.module_aliases.insert("aws_sdk_dynamodb".to_owned());
        let mut collector = FilePreCollector { ctx: &mut ctx };
        collector.visit_file(file);
        ctx
    }

    pub(super) fn is_dynamo_client_type(&self, mut ty: &Type) -> bool {
        for _ in 0..8 {
            match ty {
                Type::Reference(r) => ty = &r.elem,
                Type::Paren(p) => ty = &p.elem,
                Type::Group(g) => ty = &g.elem,
                Type::Path(tp) if tp.qself.is_none() => {
                    if let Some(inner) = unwrap_wrapper_type(&tp.path) {
                        ty = inner;
                    } else {
                        return self.is_client_path(&tp.path);
                    }
                }
                _ => return false,
            }
        }
        false
    }

    fn is_client_path(&self, path: &Path) -> bool {
        let segs: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        if segs.len() == 1 {
            return self.client_type_names.contains(&segs[0]);
        }
        segs.last().is_some_and(|last| last == "Client")
            && segs.iter().any(|s| self.module_aliases.contains(s))
    }

    pub(super) fn is_dynamo_client_expr(
        &self,
        mut expr: &Expr,
        is_bound: &impl Fn(&str) -> bool,
    ) -> bool {
        for _ in 0..8 {
            match expr {
                Expr::Reference(r) => expr = &r.expr,
                Expr::Paren(p) => expr = &p.expr,
                Expr::Unary(u) if matches!(u.op, syn::UnOp::Deref(_)) => expr = &u.expr,
                Expr::Await(a) => expr = &a.base,
                Expr::Try(t) => expr = &t.expr,
                Expr::MethodCall(mc)
                    if matches!(
                        mc.method.to_string().as_str(),
                        "clone" | "as_ref" | "as_deref" | "unwrap" | "expect"
                    ) =>
                {
                    expr = &mc.receiver;
                }
                Expr::Path(p) => {
                    return p
                        .path
                        .get_ident()
                        .is_some_and(|id| is_bound(&id.to_string()));
                }
                Expr::Field(f) => {
                    return matches!(&f.member, Member::Named(id) if self.struct_client_fields.contains(&id.to_string()));
                }
                Expr::Call(call) => {
                    if let Expr::Path(p) = &*call.func {
                        let segs: Vec<String> = p
                            .path
                            .segments
                            .iter()
                            .map(|s| s.ident.to_string())
                            .collect();
                        if segs
                            .last()
                            .is_some_and(|m| matches!(m.as_str(), "new" | "from_conf" | "from_env"))
                        {
                            let prefix = &segs[..segs.len() - 1];
                            return match prefix {
                                [single] => self.client_type_names.contains(single),
                                [first, .., last] => {
                                    last == "Client" && self.module_aliases.contains(first)
                                }
                                [] => false,
                            };
                        }
                    }
                    return false;
                }
                _ => return false,
            }
        }
        false
    }
}

fn unwrap_wrapper_type(path: &Path) -> Option<&Type> {
    let seg = path.segments.last()?;
    let name = seg.ident.to_string();
    if !matches!(
        name.as_str(),
        "Box" | "Arc" | "Rc" | "Option" | "OnceLock" | "OnceCell" | "Mutex" | "RwLock"
    ) {
        return None;
    }
    let PathArguments::AngleBracketed(args) = &seg.arguments else {
        return None;
    };
    args.args.iter().find_map(|arg| match arg {
        GenericArgument::Type(ty) => Some(ty),
        _ => None,
    })
}

struct FilePreCollector<'a> {
    ctx: &'a mut RustClientContext,
}

impl<'ast, 'a> Visit<'ast> for FilePreCollector<'a> {
    fn visit_item_use(&mut self, node: &'ast ItemUse) {
        collect_use_tree(&node.tree, Vec::new(), self.ctx);
    }

    fn visit_item_struct(&mut self, node: &'ast ItemStruct) {
        for field in &node.fields {
            if let Some(ident) = &field.ident {
                if self.ctx.is_dynamo_client_type(&field.ty) {
                    self.ctx.struct_client_fields.insert(ident.to_string());
                }
            }
        }
        visit::visit_item_struct(self, node);
    }
}

fn collect_use_tree(tree: &UseTree, mut prefix: Vec<String>, ctx: &mut RustClientContext) {
    match tree {
        UseTree::Path(p) => {
            prefix.push(p.ident.to_string());
            collect_use_tree(&p.tree, prefix, ctx);
        }
        UseTree::Name(n) => {
            let name = n.ident.to_string();
            prefix.push(name.clone());
            record_use_path(&prefix, &name, ctx);
        }
        UseTree::Rename(r) => {
            let orig = r.ident.to_string();
            let alias = r.rename.to_string();
            prefix.push(orig);
            record_use_path(&prefix, &alias, ctx);
        }
        UseTree::Glob(_) => {
            if prefix.as_slice() == ["aws_sdk_dynamodb"] {
                ctx.client_type_names.insert("Client".to_owned());
            }
        }
        UseTree::Group(g) => {
            for item in &g.items {
                collect_use_tree(item, prefix.clone(), ctx);
            }
        }
    }
}

fn record_use_path(path: &[String], local: &str, ctx: &mut RustClientContext) {
    match path {
        [root] if root == "aws_sdk_dynamodb" => {
            ctx.module_aliases.insert(local.to_owned());
        }
        [root, item] if root == "aws_sdk_dynamodb" && item == "Client" => {
            ctx.client_type_names.insert(local.to_owned());
        }
        _ => {}
    }
}
