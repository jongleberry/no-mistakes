use super::provenance::{eval_expr, FileEnv, PathKind};
use std::collections::HashMap;
use syn::punctuated::Punctuated;
use syn::{Expr, Lit, Token};

pub(super) fn eval_macro(
    mac: &syn::Macro,
    file_env: &FileEnv<'_>,
    locals: &HashMap<String, PathKind>,
) -> PathKind {
    let Some(name) = mac.path.segments.last().map(|s| s.ident.to_string()) else {
        return PathKind::Other;
    };
    match name.as_str() {
        "env" | "option_env" => syn::parse2::<syn::LitStr>(mac.tokens.clone())
            .ok()
            .filter(|lit| lit.value() == "CARGO_MANIFEST_DIR")
            .map_or(PathKind::Other, |_| PathKind::Root("CARGO_MANIFEST_DIR", 0)),
        "concat" => {
            let Ok(parts) = mac.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
            else {
                return PathKind::Other;
            };
            let mut root = PathKind::Other;
            let mut suffix = String::new();
            for part in parts {
                if let Expr::Lit(syn::ExprLit {
                    lit: Lit::Str(value),
                    ..
                }) = part
                {
                    suffix.push_str(&value.value());
                } else {
                    root = eval_expr(&part, file_env, locals);
                    suffix.clear();
                }
            }
            extend(root, &suffix, file_env.fixture_dirs)
        }
        _ => PathKind::Other,
    }
}

pub(super) fn eval_call(
    call: &syn::ExprCall,
    file_env: &FileEnv<'_>,
    locals: &HashMap<String, PathKind>,
) -> PathKind {
    let Expr::Path(func) = &*call.func else {
        return PathKind::Other;
    };
    let segs: Vec<_> = func
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    let tail: Vec<_> = segs.iter().map(String::as_str).collect();
    match tail.as_slice() {
        ["current_dir"] | [.., "env", "current_dir"] => PathKind::Root("current_dir", 0),
        ["Path", "new"]
        | ["std", "path", "Path", "new"]
        | ["PathBuf", "from"]
        | ["std", "path", "PathBuf", "from"]
        | ["Some"]
            if call.args.len() == 1 =>
        {
            eval_expr(&call.args[0], file_env, locals)
        }
        [name] => file_env
            .fn_returns
            .get(*name)
            .copied()
            .unwrap_or(PathKind::Unresolved),
        _ => PathKind::Unresolved,
    }
}

pub(super) fn eval_method_call(
    call: &syn::ExprMethodCall,
    file_env: &FileEnv<'_>,
    locals: &HashMap<String, PathKind>,
) -> PathKind {
    let recv = eval_expr(&call.receiver, file_env, locals);
    match call.method.to_string().as_str() {
        "join" if call.args.len() == 1 => {
            let arg = eval_expr(&call.args[0], file_env, locals);
            apply_join(recv, &call.args[0], arg, file_env.fixture_dirs)
        }
        "parent" => extend(recv, "..", file_env.fixture_dirs),
        "ancestors" | "nth" | "as_path" | "to_path_buf" | "canonicalize" | "clone" | "unwrap"
        | "expect" | "as_deref" | "as_ref" | "into" => recv,
        _ => PathKind::Other,
    }
}

pub(super) fn apply_join(
    base: PathKind,
    arg_expr: &Expr,
    arg_kind: PathKind,
    fixture_dirs: &[&str],
) -> PathKind {
    if let Expr::Lit(syn::ExprLit {
        lit: Lit::Str(value),
        ..
    }) = arg_expr
    {
        return extend(base, &value.value(), fixture_dirs);
    }
    match arg_kind {
        PathKind::Other => match base {
            PathKind::Root(_, 1..) => PathKind::Unresolved,
            other => other,
        },
        _ => arg_kind,
    }
}

fn extend(base: PathKind, suffix: &str, dirs: &[&str]) -> PathKind {
    let PathKind::Root(origin, mut depth) = base else {
        return base;
    };
    for segment in suffix.split(['/', '\\']) {
        match segment {
            "" | "." => {}
            ".." => depth = depth.saturating_sub(1),
            _ if depth > 0 || dirs.contains(&segment) => depth += 1,
            _ => {}
        }
    }
    PathKind::Root(origin, depth)
}

pub(super) fn path_str_names_fixture(value: &str, fixture_dirs: &[&str]) -> bool {
    extend(PathKind::Root("", 0), value, fixture_dirs)
        .is_live()
        .is_none()
}

pub(super) fn is_non_live_root_literal(value: &str, fixture_dirs: &[&str]) -> bool {
    std::path::Path::new(value).has_root() || path_str_names_fixture(value, fixture_dirs)
}
