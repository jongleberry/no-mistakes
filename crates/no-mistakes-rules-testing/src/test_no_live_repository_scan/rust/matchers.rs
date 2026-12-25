use super::super::config::Options;
use super::super::RULE_ID;
use super::names::FileNames;
use super::provenance::{eval_block, eval_expr, FileEnv, PathKind, UNRESOLVED};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashMap;
use std::path::Path;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{Attribute, Expr, Meta, Token};

pub(super) fn path_looks_like_test(path: &Path) -> bool {
    let in_tests_dir = path.components().any(|c| c.as_os_str() == "tests");
    let test_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n == "tests.rs" || n.ends_with("_tests.rs") || n.ends_with("_test.rs"));
    in_tests_dir || test_name
}

pub(super) fn match_call_target(
    func: &Expr,
    names: &FileNames,
    options: &Options,
) -> Option<String> {
    let Expr::Path(path) = func else {
        return None;
    };
    let segs: Vec<_> = path
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    let tail: Vec<_> = segs.iter().map(String::as_str).collect();
    let resolved = names.resolve(&segs);
    if let Some(hit) = builtin(&segs, names).or_else(|| builtin(&resolved, names)) {
        return Some(hit.to_string());
    }
    options.entrypoints.iter().find_map(|entry| {
        let parts: Vec<_> = entry.split("::").collect();
        (tail.len() >= parts.len() && tail[tail.len() - parts.len()..] == parts[..])
            .then(|| format!("entrypoint:{entry}|analysis entrypoint `{entry}`"))
    })
}

fn builtin(path: &[String], names: &FileNames) -> Option<&'static str> {
    let path: Vec<_> = path.iter().map(String::as_str).collect();
    match path.as_slice() {
        [.., "fs", "read_dir"] => Some("fs::read_dir|directory enumerator `read_dir`"),
        ["read_dir"] if !names.declares_fn("read_dir") => {
            Some("fs::read_dir|directory enumerator `read_dir`")
        }
        [.., "WalkDir", "new"] => Some("WalkDir::new|directory walker `WalkDir::new`"),
        [.., "WalkBuilder", "new"] => Some("WalkBuilder::new|directory walker `WalkBuilder::new`"),
        [.., "glob", "glob" | "glob_with"] => Some("glob::glob|directory globber"),
        _ => None,
    }
}

pub(super) fn find_live_arg(
    expr: &Expr,
    file_env: &FileEnv<'_>,
    locals: &HashMap<String, PathKind>,
) -> Option<(usize, &'static str)> {
    let kind = eval_expr(expr, file_env, locals);
    if let PathKind::Root(_, 1..) = kind {
        return None;
    }
    if let Some(origin) = kind.is_live() {
        return Some((expr.span().start().line, origin));
    }
    match expr {
        Expr::Reference(r) => find_live_arg(&r.expr, file_env, locals),
        Expr::Paren(p) => find_live_arg(&p.expr, file_env, locals),
        Expr::Group(g) => find_live_arg(&g.expr, file_env, locals),
        Expr::Array(arr) => arr
            .elems
            .iter()
            .find_map(|e| find_live_arg(e, file_env, locals)),
        Expr::Tuple(t) => t
            .elems
            .iter()
            .find_map(|e| find_live_arg(e, file_env, locals)),
        Expr::Struct(s) => s
            .fields
            .iter()
            .find_map(|f| find_live_arg(&f.expr, file_env, locals)),
        Expr::Call(c) => c
            .args
            .iter()
            .find_map(|a| find_live_arg(a, file_env, locals)),
        Expr::Macro(m) => m
            .mac
            .parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
            .ok()
            .and_then(|items| {
                items
                    .iter()
                    .find_map(|e| find_live_arg(e, file_env, locals))
            }),
        Expr::Block(b) => {
            let mut sub = locals.clone();
            eval_block(&b.block, file_env, &mut sub)
                .is_live()
                .map(|origin| (expr.span().start().line, origin))
        }
        _ => None,
    }
}

pub(super) fn build_finding(
    file: &str,
    line: usize,
    target: String,
    origin: &str,
    subject: &str,
) -> RuleFinding {
    let (target, description) = if origin == UNRESOLVED {
        (
            UNRESOLVED.to_owned(),
            "unresolved root: test passes a path that cannot be traced".to_owned(),
        )
    } else {
        (
            target,
            format!("test passes live repository path ({origin})"),
        )
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: line.max(1),
        message: format!(
            "{description} to {subject} — pass a saved fixture directory under configured `fixtureDirs` or a temporary workspace instead"
        ),
        import: None,
        target: Some(target),
    }
}

pub(super) fn has_test_attr(attrs: &[Attribute]) -> bool {
    attrs
        .iter()
        .any(|a| a.path().segments.last().is_some_and(|s| s.ident == "test"))
}

pub(super) fn has_cfg_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("cfg")
            && attr
                .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
                .is_ok_and(|metas| metas.iter().any(meta_mentions_test))
    })
}

fn meta_mentions_test(meta: &Meta) -> bool {
    match meta {
        Meta::Path(p) => p.is_ident("test"),
        Meta::List(list) if !list.path.is_ident("not") => list
            .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            .is_ok_and(|nested| nested.iter().any(meta_mentions_test)),
        _ => false,
    }
}
