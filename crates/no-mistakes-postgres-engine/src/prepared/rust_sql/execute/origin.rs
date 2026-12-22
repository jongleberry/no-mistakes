use syn::ext::IdentExt;
use syn::visit::Visit;
use syn::{spanned::Spanned, Expr, Ident, Macro, Path};

pub(super) enum Root<'a> {
    Sql {
        start: u32,
        path: &'a Path,
        invocation: &'a Macro,
    },
    Call {
        start: u32,
        path: &'a Path,
        args: &'a syn::punctuated::Punctuated<Expr, syn::Token![,]>,
    },
    Builder {
        start: u32,
        end: u32,
        line: u32,
        receiver: &'a Expr,
    },
    Local(&'a Ident),
}

pub(super) struct Built<'a> {
    pub root: Root<'a>,
    pub binds: Vec<Option<&'a Expr>>,
    pub cloned: bool,
    mutations: super::mutations::Names,
}

pub(super) fn built(expr: &Expr) -> Option<Built<'_>> {
    match expr {
        Expr::Paren(inner) => built(&inner.expr),
        Expr::MethodCall(call) if call.method == "build" && call.args.is_empty() => {
            let range = call.span().byte_range();
            Some(Built {
                root: Root::Builder {
                    start: byte_start(call),
                    end: range.end as u32,
                    line: call.span().start().line as u32,
                    receiver: &call.receiver,
                },
                binds: Vec::new(),
                cloned: false,
                mutations: Default::default(),
            })
        }
        Expr::MethodCall(call) => {
            let method = call.method.unraw();
            if (method == "bind" || method == "persistent") && call.args.len() == 1 {
                let mut built = built(&call.receiver)?;
                let argument = call.args.first()?;
                // The receiver captures its binds before this argument runs.
                if method == "bind" {
                    built
                        .binds
                        .push((!built.mutations.affects(argument)).then_some(argument));
                }
                built.mutations.visit_expr(argument);
                Some(built)
            } else if method == "clone" && call.args.is_empty() {
                let mut built = built(&call.receiver)?;
                built.cloned = true;
                Some(built)
            } else {
                None
            }
        }
        Expr::Call(call) => {
            let path = super::super::callee::path(&call.func)?;
            if let Some(inner) = clone_call_target(path, &call.args) {
                if let Some(mut built) = built(inner) {
                    built.cloned = true;
                    return Some(built);
                }
            }
            Some(Built {
                root: Root::Call {
                    start: byte_start(call),
                    path,
                    args: &call.args,
                },
                binds: Vec::new(),
                cloned: false,
                mutations: Default::default(),
            })
        }
        Expr::Macro(invocation) if sql_macro(&invocation.mac) => Some(Built {
            root: Root::Sql {
                start: byte_start(&invocation.mac),
                path: &invocation.mac.path,
                invocation: &invocation.mac,
            },
            binds: Vec::new(),
            cloned: false,
            mutations: Default::default(),
        }),
        Expr::Path(path) => path.path.get_ident().map(|name| Built {
            root: Root::Local(name),
            binds: Vec::new(),
            cloned: false,
            mutations: Default::default(),
        }),
        _ => None,
    }
}

pub(super) fn allow_chain(allowed: &mut crate::fx::FxHashSet<usize>, expr: &Expr) {
    allowed.insert(std::ptr::from_ref(expr) as usize);
    match expr {
        Expr::Paren(inner) => allow_chain(allowed, &inner.expr),
        Expr::MethodCall(call) => {
            let method = call.method.unraw();
            if ((method == "bind" || method == "persistent") && call.args.len() == 1)
                || (method == "clone" && call.args.is_empty())
            {
                allow_chain(allowed, &call.receiver);
            }
        }
        Expr::Call(call) => {
            mark_callee_expr(allowed, &call.func);
            if let Some(path) = super::super::callee::path(&call.func) {
                if let Some(inner) = clone_call_target(path, &call.args) {
                    mark_ref_arg(allowed, &call.args[0]);
                    allow_chain(allowed, inner);
                }
            }
        }
        _ => {}
    }
}

fn mark_callee_expr(allowed: &mut crate::fx::FxHashSet<usize>, mut expr: &Expr) {
    loop {
        allowed.insert(std::ptr::from_ref(expr) as usize);
        let Expr::Paren(inner) = expr else { break };
        expr = &inner.expr;
    }
}

fn mark_ref_arg(allowed: &mut crate::fx::FxHashSet<usize>, mut expr: &Expr) {
    loop {
        allowed.insert(std::ptr::from_ref(expr) as usize);
        match expr {
            Expr::Paren(inner) => expr = &inner.expr,
            Expr::Reference(_) => break,
            _ => break,
        }
    }
}

fn clone_call_target<'a>(
    path: &Path,
    args: &'a syn::punctuated::Punctuated<Expr, syn::Token![,]>,
) -> Option<&'a Expr> {
    if args.len() != 1 || !is_trait_clone_path(path) {
        return None;
    }
    let mut arg = &args[0];
    while let Expr::Paren(inner) = arg {
        arg = &inner.expr;
    }
    match arg {
        Expr::Reference(reference) if reference.mutability.is_none() => Some(&reference.expr),
        _ => None,
    }
}

fn is_trait_clone_path(path: &Path) -> bool {
    let names: Vec<_> = path
        .segments
        .iter()
        .map(|segment| segment.ident.unraw().to_string())
        .collect();
    matches!(
        names
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice(),
        ["Clone", "clone"] | ["std" | "core", "clone", "Clone", "clone"]
    )
}

pub(super) fn byte_start(spanned: &impl syn::spanned::Spanned) -> u32 {
    spanned.span().byte_range().start as u32
}

pub(super) fn sql_macro(invocation: &Macro) -> bool {
    matches!(
        invocation
            .path
            .segments
            .last()
            .map(|segment| segment.ident.unraw().to_string())
            .as_deref(),
        Some(
            "query"
                | "query_as"
                | "query_scalar"
                | "query_unchecked"
                | "query_as_unchecked"
                | "query_scalar_unchecked"
        )
    )
}
