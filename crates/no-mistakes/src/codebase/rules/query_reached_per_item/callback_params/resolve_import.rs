use super::super::config::{sink, Sinks};
use super::resolve::ResolveContext;
use super::ArgOutcome;
use crate::codebase::dependencies::extract::ImportedBinding;
use crate::codebase::dependencies::graph::ImportTarget;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::config::v2::NoMistakesConfig;
use crate::fx::{FxHashMap, FxHashSet};

type ImportSelectors<'a> = FxHashMap<&'a str, FxHashSet<&'a str>>;

#[derive(Clone, Copy)]
pub(in super::super) struct CallbackSinks<'a> {
    pub current: &'a Sinks<'a>,
    pub known_imports: &'a ImportSelectors<'a>,
}

pub(in super::super) fn known_imports<'a>(
    config: &'a NoMistakesConfig,
    effects: &[String],
) -> ImportSelectors<'a> {
    let mut selectors = ImportSelectors::default();
    for target in effects.iter().flat_map(|kind| &config.effects[kind].targets) {
        selectors.entry(&target.module).or_default().insert(&target.export);
    }
    selectors
}

pub(super) fn find_import_binding<'a>(ts: &'a TsFileFacts, name: &str) -> Option<&'a ImportedBinding> {
    ts.imported_bindings
        .iter()
        .find(|binding| !binding.is_type_only && binding.local == name)
}

pub(super) fn check_imported(
    ctx: &ResolveContext<'_>,
    display: &str,
    specifier: &str,
    export_path: &str,
    out: &mut ArgOutcome,
) -> bool {
    let direct = if ctx.sinks.current.matches_target(specifier, export_path) {
        Some(false)
    } else {
        sink(ctx.effect, display)
    };
    if let Some(tx) = direct {
        out.merge_direct(display, tx);
    }
    let declared = direct.is_some()
        || ctx.sinks.known_imports.get(specifier).is_some_and(|exports| exports.contains(export_path));
    let Some(ImportTarget::File(target_file)) = ctx.graph.import_target(ctx.file, specifier) else {
        return declared;
    };
    let Some(nodes) = ctx.graph.resolve_exported_callable_root(target_file, export_path) else {
        return declared;
    };
    let matched = declared || !nodes.is_empty();
    for node in nodes {
        if ctx.sinks.current.contains_node(&node) {
            out.merge_direct(display, false);
        } else {
            out.push_node(ctx.excluded, node);
        }
    }
    matched
}
