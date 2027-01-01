use super::super::modules::module_file;
use super::super::resolve::FileCtx;
use super::super::tags::imported_with_kind;
use super::super::text::whole_quoted;
use no_mistakes_core::codebase::dependencies::extract::{ImportKind, ImportedBindingKind};
use std::path::PathBuf;

pub(super) fn import_namespace(ctx: &FileCtx<'_>, name: &str) -> Option<PathBuf> {
    let (binding, kind) = imported_with_kind(ctx.ts, name)?;
    if binding.kind != ImportedBindingKind::Namespace {
        return None;
    }
    module_file(
        ctx.graph,
        ctx.facts,
        ctx.catalog,
        ctx.file,
        &binding.specifier,
        kind,
    )
}

pub(super) fn import_equals(ctx: &FileCtx<'_>, name: &str) -> Option<PathBuf> {
    if let Some(spec) = super::super::fact_reads::require_specifier(&ctx.ts.namespaces, name) {
        return module_file(
            ctx.graph,
            ctx.facts,
            ctx.catalog,
            ctx.file,
            spec,
            ImportKind::Require,
        );
    }
    let marker = format!("import {name} = require(");
    let mut rest = ctx.source;
    while let Some(index) = rest.find(&marker) {
        let after = &rest[index + marker.len()..];
        if let Some(spec) = whole_quoted(after) {
            if ctx
                .ts
                .namespaces
                .opaque_specifiers
                .iter()
                .any(|item| item == spec)
            {
                return module_file(
                    ctx.graph,
                    ctx.facts,
                    ctx.catalog,
                    ctx.file,
                    spec,
                    ImportKind::Require,
                );
            }
        }
        rest = &rest[index + marker.len()..];
    }
    None
}

pub(super) fn import_module(ctx: &FileCtx<'_>, start: u32, end: u32) -> Option<PathBuf> {
    let window = ctx.source.get(start as usize..end as usize).unwrap_or("");
    let (spec, kind) =
        super::super::fact_reads::depth_zero_module_load(&ctx.ts.namespaces, window, start)?;
    module_file(ctx.graph, ctx.facts, ctx.catalog, ctx.file, &spec, kind)
}
