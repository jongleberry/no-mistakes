use super::{abs_from_ctx, Ctx};
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod parse;
pub(super) use parse::{parse_mains, ParsedMains, WranglerEnv};

enum ReadMains {
    Found(Vec<String>),
    ParseFailed,
    Missing,
}

pub(super) fn deps(
    raw_path: &str,
    env: WranglerEnv<'_>,
    has_explicit_main: bool,
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> Vec<VitestSetupDependency> {
    let wrangler_abs = abs_from_ctx(raw_path, ctx);
    let mut out = vec![abs_dep(wrangler_abs.clone(), expr, ctx)];
    let mut emitted_dynamic = false;
    if let WranglerEnv::Dynamic(env_expr) = &env {
        out.push(dynamic_dep_with_trigger(env_expr, &wrangler_abs, ctx));
        emitted_dynamic = true;
    }
    if !has_explicit_main {
        match read_mains(&wrangler_abs, &env) {
            ReadMains::Found(mains) => {
                let base = wrangler_abs.parent().unwrap_or(Path::new("."));
                for main_rel in mains {
                    out.push(abs_dep(normalize_path(&base.join(main_rel)), expr, ctx));
                }
            }
            ReadMains::ParseFailed if !emitted_dynamic => {
                out.push(dynamic_dep_with_trigger(expr, &wrangler_abs, ctx));
            }
            ReadMains::ParseFailed | ReadMains::Missing => {}
        }
    }
    out
}

pub(super) fn is_config_path(raw: &str) -> bool {
    Path::new(raw)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "json" | "jsonc" | "toml"))
}

fn read_mains(path: &Path, env: &WranglerEnv<'_>) -> ReadMains {
    let Ok(source) = crate::integration_tests::runner_config::read_request_source(path) else {
        return ReadMains::Missing;
    };
    let Some(ext) = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
    else {
        return ReadMains::ParseFailed;
    };
    match parse_mains(&source, &ext, env) {
        ParsedMains::Ok(mains) => ReadMains::Found(mains),
        ParsedMains::Invalid => ReadMains::ParseFailed,
    }
}

pub(super) fn abs_dep(
    path: PathBuf,
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> VitestSetupDependency {
    let specifier = crate::integration_tests::test_config::jest::mapper::slash_path(&path);
    build_dep(Some(specifier), None, expr, ctx)
}

pub(super) fn dynamic_dep(expr: &Expression<'_>, ctx: &Ctx<'_, '_>) -> VitestSetupDependency {
    let text = expr.span().source_text(ctx.source).to_string();
    let mut dep = build_dep(None, Some(text), expr, ctx);
    dep.trigger_paths = super::super::dynamic_triggers::dynamic_trigger_paths(expr, ctx);
    dep
}

pub(super) fn dynamic_dep_with_trigger(
    expr: &Expression<'_>,
    extra_trigger: &Path,
    ctx: &Ctx<'_, '_>,
) -> VitestSetupDependency {
    let mut dep = dynamic_dep(expr, ctx);
    dep.trigger_paths.insert(extra_trigger.to_path_buf());
    dep
}

fn build_dep(
    specifier: Option<String>,
    dynamic_expression: Option<String>,
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> VitestSetupDependency {
    let declaration_line =
        crate::codebase::ts_source::line_number(ctx.source, expr.span().start) as u32;
    VitestSetupDependency {
        field: VitestSetupField::SetupFiles,
        specifier,
        dynamic_expression,
        needs_final_catalog_reparse: false,
        unresolved_config_extends: None,
        config_extends_provenance: false,
        resolved_path: None,
        resolution_base: ctx.path.parent().unwrap_or(Path::new(".")).to_path_buf(),
        declaration_path: ctx.path.to_path_buf(),
        declaration_line,
        trigger_paths: BTreeSet::from([ctx.path.to_path_buf()]),
        resolver_candidate_paths: BTreeSet::new(),
        conservative_specifiers: BTreeSet::new(),
        transitive_trigger_paths: BTreeSet::new(),
    }
}
