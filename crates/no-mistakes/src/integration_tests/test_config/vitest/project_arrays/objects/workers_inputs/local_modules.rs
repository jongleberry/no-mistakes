use super::super::{shared, Ctx};
use super::resolve::{self, Binding};
use crate::integration_tests::runner_config;
use crate::integration_tests::test_config::vitest::project_arrays::imports::import_sources;
use oxc_ast::ast::{Expression, FunctionBody, IdentifierReference, StringLiteral, TemplateLiteral};
use oxc_ast_visit::{walk, Visit};
use std::collections::BTreeSet;
use std::path::PathBuf;

const MAX_LOCAL_DEPTH: usize = 6;
const MAX_LOCAL_MODULES: usize = 32;

pub(super) enum LocalCloudflare {
    Uses(PathBuf),
    None,
    Unknown,
}

pub(super) fn is_workers_pool_specifier(source: &str) -> bool {
    source == "@cloudflare/vitest-pool-workers"
        || source.starts_with("@cloudflare/vitest-pool-workers/")
}

pub(super) fn is_cloudflare_plugin_specifier(source: &str) -> bool {
    is_workers_pool_specifier(source)
        || source == "@cloudflare/vitest-plugin"
        || source.starts_with("@cloudflare/vitest-plugin/")
}

pub(super) fn is_local_import_source(source: &str, ctx: &Ctx<'_, '_>) -> bool {
    source.starts_with('.') || ctx.resolver.matches_paths_alias(source, ctx.path)
}

pub(super) fn classify_expr_local_cloudflare(
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> Option<LocalCloudflare> {
    let mut visitor = ExprSignals {
        ctx,
        seen: BTreeSet::new(),
        names: BTreeSet::new(),
        mentions_workers_pool: false,
    };
    visitor.visit_expression(expr);
    let mut saw_local = false;
    let mut saw_unknown = false;
    let mut seen_paths = BTreeSet::new();
    for name in visitor.names {
        let Some(import) = ctx.imports.get(&name) else {
            continue;
        };
        if is_cloudflare_plugin_specifier(&import.source) {
            return Some(LocalCloudflare::Uses(ctx.path.to_path_buf()));
        }
        if !is_local_import_source(&import.source, ctx) {
            continue;
        }
        saw_local = true;
        match classify_local_source(&import.source, ctx.path, ctx, 0, &mut seen_paths) {
            LocalCloudflare::Uses(path) => return Some(LocalCloudflare::Uses(path)),
            LocalCloudflare::Unknown => saw_unknown = true,
            LocalCloudflare::None => {}
        }
    }
    if saw_unknown {
        Some(LocalCloudflare::Unknown)
    } else if saw_local {
        Some(LocalCloudflare::None)
    } else {
        None
    }
}

pub(in super::super) fn is_workers_pool_expr<'a>(
    value: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> Option<bool> {
    if let Binding::Resolved(resolved) = resolve::resolve_binding(value, ctx) {
        if let Some(pool) = shared::optional_string(resolved, ctx.source) {
            return Some(is_workers_pool_specifier(&pool));
        }
    }
    let mut visitor = ExprSignals {
        ctx,
        seen: BTreeSet::new(),
        names: BTreeSet::new(),
        mentions_workers_pool: false,
    };
    visitor.visit_expression(value);
    if visitor.mentions_workers_pool {
        return Some(true);
    }
    if matches!(
        classify_expr_local_cloudflare(value, ctx),
        Some(LocalCloudflare::Uses(_))
    ) {
        return Some(true);
    }
    None
}

fn classify_local_source(
    source: &str,
    from: &std::path::Path,
    ctx: &Ctx<'_, '_>,
    depth: usize,
    seen: &mut BTreeSet<PathBuf>,
) -> LocalCloudflare {
    if depth >= MAX_LOCAL_DEPTH || seen.len() >= MAX_LOCAL_MODULES {
        return LocalCloudflare::Unknown;
    }
    let Some(path) = ctx.resolver.resolve(source, from).filter(|p| {
        crate::integration_tests::test_config::vitest::setup_resolution::is_runtime_module(p)
    }) else {
        return LocalCloudflare::Unknown;
    };
    if !seen.insert(path.clone()) {
        return LocalCloudflare::None;
    }
    let Ok(text) = runner_config::read_request_source(&path) else {
        return LocalCloudflare::Unknown;
    };
    let parsed = runner_config::with_program(&path, &text, |program, _| import_sources(program));
    let Ok(sources) = parsed else {
        return LocalCloudflare::Unknown;
    };
    let mut saw_unknown = false;
    for (specifier, _) in sources {
        if is_cloudflare_plugin_specifier(&specifier) {
            return LocalCloudflare::Uses(path);
        }
        if specifier.starts_with('.') || ctx.resolver.matches_paths_alias(&specifier, &path) {
            match classify_local_source(&specifier, &path, ctx, depth + 1, seen) {
                LocalCloudflare::Uses(hit) => return LocalCloudflare::Uses(hit),
                LocalCloudflare::Unknown => saw_unknown = true,
                LocalCloudflare::None => {}
            }
        }
    }
    if saw_unknown {
        LocalCloudflare::Unknown
    } else {
        LocalCloudflare::None
    }
}

struct ExprSignals<'a, 'b> {
    ctx: &'b Ctx<'a, 'b>,
    seen: BTreeSet<String>,
    names: BTreeSet<String>,
    mentions_workers_pool: bool,
}

impl<'a> ExprSignals<'a, '_> {
    fn visit_body(&mut self, body: &FunctionBody<'a>) {
        walk::walk_function_body(self, body);
    }
}

impl<'a> Visit<'a> for ExprSignals<'a, '_> {
    fn visit_identifier_reference(&mut self, ident: &IdentifierReference<'a>) {
        let name = ident.name.as_str();
        self.names.insert(name.to_string());
        if !self.seen.insert(name.to_string()) {
            return;
        }
        if let Some(bound) = self.ctx.bindings.get(name) {
            self.visit_expression(bound);
        }
        if let Some(body) = self.ctx.functions.get(name) {
            self.visit_body(body);
        }
        walk::walk_identifier_reference(self, ident);
    }

    fn visit_string_literal(&mut self, lit: &StringLiteral<'a>) {
        if lit.value.as_str().is_some_and(is_workers_pool_specifier) {
            self.mentions_workers_pool = true;
        }
    }

    fn visit_template_literal(&mut self, lit: &TemplateLiteral<'a>) {
        if lit
            .quasis
            .iter()
            .any(|q| q.value.raw.contains("@cloudflare/vitest-pool-workers"))
        {
            self.mentions_workers_pool = true;
        }
        walk::walk_template_literal(self, lit);
    }
}
