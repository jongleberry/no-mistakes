use super::{abs_from_ctx, Ctx};
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn deps(
    raw_path: &str,
    environment: Option<&str>,
    has_explicit_main: bool,
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> Vec<VitestSetupDependency> {
    let wrangler_abs = abs_from_ctx(raw_path, ctx);
    let mut out = vec![abs_dep(wrangler_abs.clone(), expr, ctx)];
    if !has_explicit_main {
        if let Some(main_rel) = read_main(&wrangler_abs, environment) {
            let base = wrangler_abs.parent().unwrap_or(Path::new("."));
            let main_abs = normalize_path(&base.join(main_rel));
            out.push(abs_dep(main_abs, expr, ctx));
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

pub(super) fn read_main(path: &Path, environment: Option<&str>) -> Option<String> {
    let source = crate::integration_tests::runner_config::read_request_source(path).ok()?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())?
        .to_ascii_lowercase();
    parse_main(&source, &ext, environment)
}

pub(super) fn parse_main(source: &str, ext: &str, environment: Option<&str>) -> Option<String> {
    match ext {
        "json" | "jsonc" => {
            let value = jsonc_parser::parse_to_serde_value::<Option<serde_json::Value>>(
                source,
                &crate::config::jsonc_parse_options(),
            )
            .ok()??;
            let env_main =
                environment.and_then(|env| value.get("env")?.get(env)?.get("main")?.as_str());
            env_main
                .or_else(|| value.get("main")?.as_str())
                .map(str::to_owned)
        }
        "toml" => {
            let value: toml::Value = toml::from_str(source).ok()?;
            let env_main =
                environment.and_then(|env| value.get("env")?.get(env)?.get("main")?.as_str());
            env_main
                .or_else(|| value.get("main")?.as_str())
                .map(str::to_owned)
        }
        _ => None,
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

pub(super) fn build_dep(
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
