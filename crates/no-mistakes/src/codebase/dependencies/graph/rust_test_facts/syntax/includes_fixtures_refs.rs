use super::super::Parsed;
use super::{expr_lit_str, is_manifest_env, normalize_fixture_literal, strip_dotdot_fixture};
use std::path::PathBuf;
use syn::Expr;

#[derive(Clone)]
pub(in super::super::super) struct IncludeDecl {
    pub(in super::super::super) scope: Vec<String>,
    pub(in super::super::super) path: PathBuf,
    pub(in super::super::super) manifest_relative: bool,
}

pub(in super::super) fn record_literal(parsed: &mut Parsed, raw: &str) {
    if let Some(norm) = normalize_fixture_literal(raw) {
        parsed.fixture_refs.push(format!("repo:{norm}"));
    }
}

pub(in super::super) fn record_method_chain(
    parsed: &mut Parsed,
    call: &syn::ExprMethodCall,
) -> bool {
    if let Some(parts) = collect_join_chain(call) {
        push_manifest_fixture_ref(parsed, &parts);
        return true;
    }
    false
}

fn collect_join_chain(call: &syn::ExprMethodCall) -> Option<Vec<String>> {
    if call.method != "join" || call.args.len() != 1 {
        return None;
    }
    let mut parts = vec![expr_lit_str(&call.args[0])?];
    let mut expr: &Expr = &call.receiver;
    loop {
        match expr {
            Expr::MethodCall(inner) if inner.method == "join" && inner.args.len() == 1 => {
                parts.push(expr_lit_str(&inner.args[0])?);
                expr = &inner.receiver;
            }
            Expr::Call(root_call)
                if root_call.args.len() == 1 && is_manifest_env(&root_call.args[0]) =>
            {
                parts.reverse();
                return Some(parts);
            }
            _ => return None,
        }
    }
}

fn push_manifest_fixture_ref(parsed: &mut Parsed, parts: &[String]) {
    let combined = super::portable_fixture_path(&parts.join("/"));
    let stripped = combined.trim_start_matches("./");
    if let Some(repo_rel) = strip_dotdot_fixture(stripped) {
        parsed.fixture_refs.push(format!("repo:{repo_rel}"));
    } else if !combined.contains("..")
        || matches!(
            stripped.trim_start_matches("../"),
            "fixtures" | "test-cases"
        )
    {
        parsed.fixture_refs.push(format!("manifest:{stripped}"));
    }
}

pub(in super::super) fn record_helper_call(parsed: &mut Parsed, call: &syn::ExprCall) {
    let Expr::Path(path) = &*call.func else {
        return;
    };
    let segs: Vec<String> = path
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    // A single component could be a field name. Only path-taking calls
    // establish a root read, since a spurious edge disables fixture fallback.
    let directory = matches!(segs.as_slice(), [.., f] if f == "read_dir")
        || matches!(segs.as_slice(), [.., ty, f] if
            (matches!(ty.as_str(), "Path" | "WalkDir") && f == "new") ||
            (ty == "PathBuf" && f == "from"));
    if directory && call.args.len() == 1 {
        if let Some(raw) = expr_lit_str(&call.args[0]) {
            let portable = super::portable_fixture_path(&raw);
            let name = portable.trim_start_matches("../");
            if matches!(name, "fixtures" | "test-cases") {
                parsed.fixture_refs.push(format!("repo:{name}"));
            }
        }
    }
    match segs.as_slice() {
        [.., f] if f == "fixture" && call.args.len() == 1 => {
            if let Some(name) = expr_lit_str(&call.args[0]) {
                parsed
                    .fixture_refs
                    .push(format!("repo:test-cases/codebase-analysis/{name}/fixture"));
            }
        }
        [.., m, f] if m == "saved_fixture" && f == "materialize" && call.args.len() == 2 => {
            if let (Some(cat), Some(name)) =
                (expr_lit_str(&call.args[0]), expr_lit_str(&call.args[1]))
            {
                parsed
                    .fixture_refs
                    .push(format!("repo:fixtures/{cat}/{name}"));
            }
        }
        _ => {}
    }
}
