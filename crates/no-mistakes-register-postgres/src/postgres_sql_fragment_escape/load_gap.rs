use super::modules::module_file;
use super::resolve::FileCtx;
use super::visible::{visible, visible_all};
pub(super) use load_gap::missing_local_export_gap;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_postgres_rules::sql_fragment_escape::load_gap::{self, LoadFacts};

pub(super) fn missing_static_load_gap(
    ts: &TsFileFacts,
    source: &str,
    relative: &str,
) -> Option<String> {
    load_gap::missing_static_load_gap(
        LoadFacts {
            namespaces: &ts.namespaces,
            value_flow: &ts.value_flow,
            imports: &ts.imports,
        },
        source,
        relative,
    )
}

pub(super) fn missing_sourced_export_gaps(ctx: &FileCtx<'_>, relative: &str) -> Vec<String> {
    let mut gaps = Vec::new();
    for export in &ctx.ts.exported_bindings {
        let Some(specifier) = &export.specifier else {
            continue;
        };
        if sourced_offset_recorded(ctx.ts, specifier, &export.local, &export.exported) {
            continue;
        }
        if !sourced_target_hides_fragment(ctx, specifier, &export.local) {
            continue;
        }
        let name = if export.local == "*" {
            export.exported.as_str()
        } else {
            export.local.as_str()
        };
        gaps.push(format!(
            "`{relative}` has no recorded export offset for `{name}`, so a re-export of an imported SQL fragment is not recovered from source text. Restore the namespace export fact and rerun the check."
        ));
    }
    gaps
}

fn sourced_offset_recorded(ts: &TsFileFacts, specifier: &str, local: &str, exported: &str) -> bool {
    ts.namespaces
        .sourced_export_offsets
        .iter()
        .any(|(spec, loc, exp, _)| spec == specifier && loc == local && exp == exported)
}

fn sourced_target_hides_fragment(ctx: &FileCtx<'_>, specifier: &str, local: &str) -> bool {
    let Some(module) = module_file(
        ctx.graph,
        ctx.facts,
        ctx.catalog,
        ctx.file,
        specifier,
        no_mistakes_core::codebase::dependencies::extract::ImportKind::Static,
    ) else {
        return false;
    };
    if local == "*" {
        return !visible_all(ctx.catalog, ctx.graph, ctx.facts, &module, &mut Vec::new())
            .is_empty();
    }
    !visible(
        ctx.catalog,
        ctx.graph,
        ctx.facts,
        &module,
        local,
        &mut Vec::new(),
    )
    .is_empty()
}
