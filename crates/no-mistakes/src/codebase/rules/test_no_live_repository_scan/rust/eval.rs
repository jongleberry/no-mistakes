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
            .map_or(PathKind::Other, |_| PathKind::LiveRoot("CARGO_MANIFEST_DIR")),
        "concat" => {
            let Ok(parts) = mac.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
            else {
                return PathKind::Other;
            };
            parts.iter().fold(PathKind::Other, |acc, part| {
                let kind = eval_expr(part, file_env, locals);
                match (acc, kind) {
                    (PathKind::Fixture, _) | (_, PathKind::Fixture) => PathKind::Fixture,
                    (PathKind::LiveRoot(o), _) | (_, PathKind::LiveRoot(o)) => apply_join(
                        PathKind::LiveRoot(o),
                        part,
                        PathKind::Other,
                        file_env.fixture_dirs,
                    ),
                    _ => PathKind::Other,
                }
            })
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
    let segs: Vec<_> = func.path.segments.iter().map(|s| s.ident.to_string()).collect();
    let tail: Vec<_> = segs.iter().map(String::as_str).collect();
    match tail.as_slice() {
        ["current_dir"] | [.., "env", "current_dir"] => PathKind::LiveRoot("current_dir"),
        ["Path", "new"]
        | ["std", "path", "Path", "new"]
        | ["PathBuf", "from"]
        | ["std", "path", "PathBuf", "from"]
        | ["Some"]
            if call.args.len() == 1 =>
        {
            eval_expr(&call.args[0], file_env, locals)
        }
        [name] => file_env.fn_returns.get(*name).copied().unwrap_or(PathKind::Other),
        _ => PathKind::Other,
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
        "parent" | "ancestors" | "nth" | "as_path" | "to_path_buf" | "canonicalize" | "clone"
        | "unwrap" | "expect" | "as_deref" | "as_ref" | "into" => recv,
        _ => PathKind::Other,
    }
}

pub(super) fn apply_join(
    base: PathKind,
    arg_expr: &Expr,
    arg_kind: PathKind,
    fixture_dirs: &[&str],
) -> PathKind {
    match base {
        PathKind::Fixture => PathKind::Fixture,
        PathKind::LiveRoot(_)
            if matches!(arg_kind, PathKind::Fixture)
                || expr_names_fixture(arg_expr, fixture_dirs) =>
        {
            PathKind::Fixture
        }
        other => other,
    }
}

fn expr_names_fixture(expr: &Expr, fixture_dirs: &[&str]) -> bool {
    let Expr::Lit(lit) = expr else {
        return false;
    };
    let Lit::Str(s) = &lit.lit else {
        return false;
    };
    path_str_names_fixture(&s.value(), fixture_dirs)
}

pub(super) fn path_str_names_fixture(value: &str, fixture_dirs: &[&str]) -> bool {
    let mut segments = Vec::new();
    for seg in value.split(['/', '\\']) {
        match seg {
            "" | "." => {}
            ".." => {
                let _ = segments.pop();
            }
            _ => segments.push(seg),
        }
    }
    segments.into_iter().any(|seg| fixture_dirs.contains(&seg))
}

pub(super) fn is_non_live_root_literal(value: &str, fixture_dirs: &[&str]) -> bool {
    std::path::Path::new(value).is_absolute() || path_str_names_fixture(value, fixture_dirs)
}
