use super::super::Parsed;
use super::{expr_lit_str, is_manifest_env, normalize_fixture_literal, strip_dotdot_fixture};
use std::path::PathBuf;
use syn::Expr;

#[derive(Clone)]
pub(in super::super::super) struct IncludeDecl {
    pub(in super::super::super) scope: Vec<String>,
    pub(in super::super::super) path: PathBuf,
    pub(in super::super::super) manifest_relative: bool,
    pub(in super::super::super) in_block: bool,
    pub(in super::super::super) test_only: bool,
    pub(in super::super::super) expr_position: bool,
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
    if call.method != "join" || call.args.len() != 1 {
        return false;
    }
    // Zero-argument thread joins are excluded above. For opaque
    // paths keep visiting the receiver so helper dependencies are retained.
    let (receiver, mut args) = join_chain(call);
    let base_call = match receiver {
        Expr::Call(base) if path_constructor(&base.func) && base.args.len() == 1 => base,
        _ => {
            parsed.unresolved_read(call);
            return false;
        }
    };
    let root = &base_call.args[0];
    let manifest = is_manifest_env(root);
    if !manifest {
        let Some(base) = expr_lit_str(root) else {
            parsed.unresolved_read(call);
            return false;
        };
        let path = super::portable_fixture_path(&base);
        let name = path.trim_start_matches("../");
        if !matches!(name, "fixtures" | "test-cases") && strip_dotdot_fixture(name).is_none() {
            parsed.unresolved_read(call);
            return false;
        }
        args.push(root);
    }
    // A prefix of a computed join is not a directory read. Visit dynamic
    // arguments for their own dependencies without revisiting the receiver.
    syn::visit::Visit::visit_expr(parsed, &base_call.func);
    args.reverse();
    if let Some(parts) = args
        .iter()
        .map(|arg| expr_lit_str(arg))
        .collect::<Option<Vec<_>>>()
    {
        if manifest {
            push_manifest_fixture_ref(parsed, &parts, call);
        } else {
            record_literal(parsed, &super::portable_fixture_path(&parts.join("/")));
        }
    } else {
        // A computed component can replace or escape even a known prefix.
        // Keep prefix edges for explanations, never as proof of completeness.
        parsed.unresolved_read(call);
        let prefix = args
            .iter()
            .map_while(|arg| expr_lit_str(arg))
            .collect::<Vec<_>>();
        let path = super::portable_fixture_path(&prefix.join("/"));
        let name = path.trim_start_matches("../");
        if matches!(name, "fixtures" | "test-cases") || strip_dotdot_fixture(name).is_some() {
            parsed
                .fixture_refs
                .push(format!("computed:manifest:{path}"));
        }
        for arg in args {
            if !matches!(arg, Expr::Lit(_)) {
                syn::visit::Visit::visit_expr(parsed, arg);
            }
        }
    }
    true
}

fn path_constructor(func: &Expr) -> bool {
    let Expr::Path(path) = func else { return false };
    let mut names = path.path.segments.iter().rev().map(|s| &s.ident);
    matches!((names.next(), names.next()), (Some(f), Some(ty))
        if (ty == "Path" && f == "new") || (ty == "PathBuf" && f == "from"))
}

fn join_chain(call: &syn::ExprMethodCall) -> (&Expr, Vec<&Expr>) {
    let mut args = vec![&call.args[0]];
    let mut expr: &Expr = &call.receiver;
    loop {
        match expr {
            Expr::MethodCall(inner) if inner.method == "join" && inner.args.len() == 1 => {
                args.push(&inner.args[0]);
                expr = &inner.receiver;
            }
            Expr::Paren(inner) => expr = &inner.expr,
            _ => return (expr, args),
        }
    }
}

fn push_manifest_fixture_ref(parsed: &mut Parsed, parts: &[String], at: &syn::ExprMethodCall) {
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
    } else {
        parsed.unresolved_read(at);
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
    let reader = matches!(segs.as_slice(), [.., f]
        if matches!(f.as_str(), "read_dir" | "read_to_string" | "read"))
        || matches!(segs.as_slice(), [.., ty, f] if
            (ty == "WalkDir" && f == "new") || (ty == "File" && f == "open"));
    if (reader || path_constructor(&call.func)) && call.args.len() == 1 {
        let arg = &call.args[0];
        if let Some(raw) = expr_lit_str(arg) {
            let portable = super::portable_fixture_path(&raw);
            let name = portable.trim_start_matches("../");
            if matches!(name, "fixtures" | "test-cases") {
                parsed.fixture_refs.push(format!("repo:{name}"));
            } else if strip_dotdot_fixture(name).is_none() {
                parsed.unresolved_read(call);
            }
        } else if !matches!(arg, Expr::MethodCall(method) if method.method == "join") {
            parsed.unresolved_read(call);
        }
    }
    match segs.as_slice() {
        [.., f] if f == "fixture" && call.args.len() == 1 => {
            if let Some(name) = expr_lit_str(&call.args[0]) {
                parsed
                    .fixture_refs
                    .push(format!("repo:test-cases/codebase-analysis/{name}/fixture"));
            } else {
                parsed.unresolved_read(call);
            }
        }
        [.., m, f] if m == "saved_fixture" && f == "materialize" && call.args.len() == 2 => {
            if let (Some(cat), Some(name)) =
                (expr_lit_str(&call.args[0]), expr_lit_str(&call.args[1]))
            {
                parsed
                    .fixture_refs
                    .push(format!("repo:fixtures/{cat}/{name}"));
            } else {
                parsed.unresolved_read(call);
            }
        }
        _ => {}
    }
}

pub(super) fn record_rerun(parsed: &mut Parsed, mac: &syn::Macro) {
    let literal = |input: syn::parse::ParseStream<'_>| {
        let text = input.parse::<syn::LitStr>()?;
        input.parse::<Option<syn::Token![,]>>()?;
        Ok(text.value())
    };
    let Ok(value) = mac.parse_body_with(literal) else {
        return;
    };
    let path = value
        .strip_prefix("cargo:rerun-if-changed=")
        .or_else(|| value.strip_prefix("cargo::rerun-if-changed="))
        .filter(|path| !path.contains(['{', '}']));
    parsed.rerun_paths.extend(path.map(str::to_owned));
}
