use super::model::{StaticWranglerConfig, WorkersWranglerConfig, WorkersWranglerEnv};
use super::{abs_from_ctx, Ctx};
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod parse;
pub(super) use parse::{parse_mains, ParsedMains, WranglerEnv};

pub(super) fn static_config(
    raw_path: &str,
    expr: &Expression<'_>,
    field: VitestSetupField,
    ctx: &Ctx<'_, '_>,
) -> WorkersWranglerConfig {
    let abs_path = abs_from_ctx(raw_path, ctx);
    WorkersWranglerConfig::Static(Box::new(StaticWranglerConfig {
        dep: abs_dep(abs_path.clone(), expr, field, ctx),
        fallback_dep: dynamic_dep_with_trigger(expr, &abs_path, field, ctx),
        abs_path,
    }))
}

pub(super) fn materialize(
    wrangler_abs: &Path,
    dep: VitestSetupDependency,
    fallback_dep: VitestSetupDependency,
    env: Option<WorkersWranglerEnv>,
    has_explicit_main: bool,
) -> Vec<VitestSetupDependency> {
    let mut out = vec![dep.clone()];
    let mut emitted_dynamic = false;
    let env_mode = match env {
        None => WranglerEnv::Default,
        Some(WorkersWranglerEnv::Static(name)) => WranglerEnv::Static(name),
        Some(WorkersWranglerEnv::Dynamic(mut env_dep)) => {
            env_dep.trigger_paths.insert(wrangler_abs.to_path_buf());
            out.push(*env_dep);
            emitted_dynamic = true;
            WranglerEnv::Dynamic
        }
    };
    if !has_explicit_main {
        match read_mains(wrangler_abs, &env_mode) {
            Some(mains) => {
                let base = wrangler_abs.parent().unwrap_or(Path::new("."));
                for main_rel in mains {
                    let main_abs = normalize_path(&base.join(main_rel));
                    let mut main_dep = dep.clone();
                    main_dep.specifier = Some(
                        crate::integration_tests::test_config::jest::mapper::slash_path(&main_abs),
                    );
                    out.push(main_dep);
                }
            }
            None if !emitted_dynamic => out.push(fallback_dep),
            None => {}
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

fn read_mains(path: &Path, env: &WranglerEnv) -> Option<Vec<String>> {
    let source = crate::integration_tests::runner_config::read_request_source(path).ok()?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())?
        .to_ascii_lowercase();
    match parse_mains(&source, &ext, env) {
        ParsedMains::Ok(mains) => Some(mains),
        ParsedMains::Invalid => None,
    }
}

pub(super) fn abs_dep(
    path: PathBuf,
    expr: &Expression<'_>,
    field: VitestSetupField,
    ctx: &Ctx<'_, '_>,
) -> VitestSetupDependency {
    let specifier = crate::integration_tests::test_config::jest::mapper::slash_path(&path);
    build_dep(Some(specifier), None, expr, field, ctx)
}

pub(super) fn dynamic_dep(
    expr: &Expression<'_>,
    field: VitestSetupField,
    ctx: &Ctx<'_, '_>,
) -> VitestSetupDependency {
    let text = expr.span().source_text(ctx.source).to_string();
    let mut dep = build_dep(None, Some(text), expr, field, ctx);
    dep.trigger_paths = super::super::dynamic_triggers::dynamic_trigger_paths(expr, ctx);
    dep
}

pub(super) fn dynamic_dep_with_trigger(
    expr: &Expression<'_>,
    extra_trigger: &Path,
    field: VitestSetupField,
    ctx: &Ctx<'_, '_>,
) -> VitestSetupDependency {
    let mut dep = dynamic_dep(expr, field, ctx);
    dep.trigger_paths.insert(extra_trigger.to_path_buf());
    dep
}

fn build_dep(
    specifier: Option<String>,
    dynamic_expression: Option<String>,
    expr: &Expression<'_>,
    field: VitestSetupField,
    ctx: &Ctx<'_, '_>,
) -> VitestSetupDependency {
    let declaration_line =
        crate::codebase::ts_source::line_number(ctx.source, expr.span().start) as u32;
    VitestSetupDependency {
        field,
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
