use super::super::analyze::Context;
use super::super::host::{TransactionFileFacts, TransactionRuleHost};
use super::{local, ResolvedApi};
use no_mistakes_ts_facts::extract::{ExportedBinding, ImportedBinding, ImportedBindingKind};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

pub(in super::super) fn binding_reaches_module<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    from: &Path,
    binding: &ImportedBinding,
    modules: &FxHashSet<&str>,
) -> bool {
    let export =
        (binding.kind != ImportedBindingKind::Namespace).then_some(binding.imported.as_str());
    reaches_module(ctx, from, &binding.specifier, export, modules)
}

pub(in super::super) fn reaches_module<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    from: &Path,
    specifier: &str,
    export: Option<&str>,
    modules: &FxHashSet<&str>,
) -> bool {
    walk(
        ctx,
        from,
        specifier,
        export,
        modules,
        &mut ReachState::default(),
    )
}

/// Keep the paths visited by the ordinary reachability walk so named wrappers
/// and intermediate barrels use the same identity check as the final callable.
pub(in super::super) fn unrelated_star<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    from: &Path,
    module: &str,
    head: &str,
    files: &FxHashSet<PathBuf>,
) -> bool {
    let modules = &ctx.targets.transaction_modules;
    let mut state = ReachState {
        configured: Some(files),
        ..ReachState::default()
    };
    !walk(ctx, from, module, Some(head), modules, &mut state) && state.crossed_star
}

#[derive(Default)]
struct ReachState<'a> {
    configured: Option<&'a FxHashSet<PathBuf>>,
    definitions: Option<FxHashSet<PathBuf>>,
    crossed_star: bool,
    stack: FxHashSet<(PathBuf, Option<String>)>,
    memo: FxHashMap<(PathBuf, Option<String>), bool>,
}

fn walk<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    from: &Path,
    spec: &str,
    export: Option<&str>,
    modules: &FxHashSet<&str>,
    state: &mut ReachState<'_>,
) -> bool {
    if modules.contains(spec) {
        return true;
    }
    let Some(target) = ctx.host.resolve_import_file(from, spec) else {
        return state.definitions.is_some() || spec.starts_with(['.', '/']);
    };
    if state.configured.is_some_and(|files| files.contains(target)) {
        return true;
    }
    let key = (target.to_path_buf(), export.map(str::to_owned));
    if let Some(done) = state.memo.get(&key) {
        return *done;
    }
    if !state.stack.insert(key.clone()) {
        return true;
    }
    let reached = walk_target(ctx, target, export, modules, state);
    state.stack.remove(&key);
    state.memo.insert(key, reached);
    reached
}

fn walk_target<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    target: &Path,
    export: Option<&str>,
    modules: &FxHashSet<&str>,
    state: &mut ReachState<'_>,
) -> bool {
    let Some(tf) = ctx.host.clean_file_facts(target) else {
        return true;
    };
    let mut exports = tf
        .exported_bindings
        .iter()
        .chain(tf.value_flow.type_exports.iter());
    if let Some(name) = export {
        let mut matched = false;
        for eb in exports.filter(|eb| eb.exported == name) {
            matched = true;
            if export_binding_reaches(ctx, target, tf, eb, modules, state) {
                return true;
            }
        }
        state.crossed_star |= !matched && !tf.star_reexport_specifiers.is_empty();
        return !matched
            && tf
                .star_reexport_specifiers
                .iter()
                .any(|s| walk(ctx, target, s, Some(name), modules, state));
    }
    tf.star_reexport_specifiers
        .iter()
        .any(|s| walk(ctx, target, s, None, modules, state))
        || exports.any(|eb| export_binding_reaches(ctx, target, tf, eb, modules, state))
}

fn export_binding_reaches<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    target: &Path,
    tf: TransactionFileFacts<'_>,
    eb: &ExportedBinding,
    modules: &FxHashSet<&str>,
    state: &mut ReachState<'_>,
) -> bool {
    if let Some(next_spec) = &eb.specifier {
        let next_export = (eb.local != "*").then_some(eb.local.as_str());
        return walk(ctx, target, next_spec, next_export, modules, state);
    }
    if let Some(imp) = tf
        .imported_bindings
        .iter()
        .chain(tf.value_flow.commonjs_imported_bindings.iter())
        .find(|b| b.local == eb.local)
    {
        let next_export =
            (imp.kind != ImportedBindingKind::Namespace).then_some(imp.imported.as_str());
        return walk(ctx, target, &imp.specifier, next_export, modules, state);
    }
    // A local const can point through a configured barrel to a different
    // implementation file. The alias walker records those intermediate files.
    let mut visited = FxHashMap::default();
    let result = local::classify_local_export(
        ctx,
        target,
        tf,
        &eb.local,
        None,
        &|spec, _| modules.contains(spec),
        &mut visited,
    );
    if let Some(files) = &mut state.definitions {
        // A star can also visit siblings that do not provide this export.
        files.insert(target.to_path_buf());
        files.extend(visited.keys().map(|(file, _)| file.clone()));
    }
    !matches!(result, ResolvedApi::Other)
        || state
            .configured
            .is_some_and(|files| visited.keys().any(|(path, _)| files.contains(path)))
}

// Start at the configured file, already resolved in the caller's project.
// An uncertain walk or a missing definition cannot prove disjointness.
pub(in super::super) fn configured_files<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    file: &Path,
    export: &str,
) -> Option<FxHashSet<PathBuf>> {
    let mut state = ReachState {
        definitions: Some(FxHashSet::default()),
        ..ReachState::default()
    };
    let head = super::split_export(export).0;
    if walk_target(ctx, file, Some(head), &FxHashSet::default(), &mut state) {
        return None;
    }
    state.definitions.filter(|files| !files.is_empty())
}
