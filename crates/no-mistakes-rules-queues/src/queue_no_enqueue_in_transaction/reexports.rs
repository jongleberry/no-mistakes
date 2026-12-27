//! Rule-local re-export and reachability resolution (unification with graph export resolution tracked in #4791).
use super::analyze::Context;
use super::host::{TransactionFileFacts, TransactionRuleHost};
use super::receivers::FileEnv;
use no_mistakes_ts_facts::extract::{
    ImportedBinding, ImportedBindingKind, ValueExpression, ValueType,
};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

#[path = "reexports_local.rs"]
mod local;
#[path = "reexports_reach.rs"]
mod reach;

pub(super) use reach::{binding_reaches_module, configured_files, reaches_module, unrelated_star};

pub(super) enum ResolvedApi {
    Target(String, String),
    Other,
    Unanalyzable,
}

pub(super) fn resolve_binding_api<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    from: &Path,
    binding: &ImportedBinding,
    suffix: Option<&str>,
    is_target: impl Fn(&str, &str) -> bool,
) -> Option<ResolvedApi> {
    let export = project_imported(binding, suffix)?;
    Some(follow_export(
        ctx,
        from,
        &binding.specifier,
        &export,
        &is_target,
    ))
}

pub(super) fn follow_export<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    from: &Path,
    specifier: &str,
    export: &str,
    is_target: &impl Fn(&str, &str) -> bool,
) -> ResolvedApi {
    walk(
        ctx,
        from,
        specifier,
        export,
        is_target,
        &mut FxHashMap::default(),
    )
}

fn walk<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    from: &Path,
    specifier: &str,
    export: &str,
    is_target: &impl Fn(&str, &str) -> bool,
    visited: &mut FxHashMap<(PathBuf, String), usize>,
) -> ResolvedApi {
    if is_target(specifier, export) {
        return ResolvedApi::Target(specifier.to_owned(), export.to_owned());
    }
    let Some(target) = ctx.host.resolve_import_file(from, specifier) else {
        return if specifier.starts_with(['.', '/']) {
            ResolvedApi::Unanalyzable
        } else {
            ResolvedApi::Other
        };
    };
    let head = export.split_once('.').map_or(export, |(head, _)| head);
    let key = (target.to_path_buf(), head.to_owned());
    if visited.get(&key).is_some_and(|&prev| export.len() >= prev) {
        return ResolvedApi::Unanalyzable;
    }
    visited.insert(key, export.len());
    let Some(tf) = ctx.host.clean_file_facts(target) else {
        return ResolvedApi::Unanalyzable;
    };
    let (head, rest) = split_export(export);
    let Some(eb) = tf.exported_bindings.iter().find(|eb| eb.exported == head) else {
        return ResolvedApi::Unanalyzable;
    };
    if let Some(next_spec) = &eb.specifier {
        let Some(next_export) = project_export(&eb.local, rest) else {
            return ResolvedApi::Unanalyzable;
        };
        return walk(ctx, target, next_spec, &next_export, is_target, visited);
    }
    let Some(imp) = find_import(tf, &eb.local) else {
        return local::classify_local_export(ctx, target, tf, &eb.local, rest, is_target, visited);
    };
    let Some(next_export) = project_imported(imp, rest) else {
        return ResolvedApi::Unanalyzable;
    };
    walk(
        ctx,
        target,
        &imp.specifier,
        &next_export,
        is_target,
        visited,
    )
}

fn find_import<'a>(tf: TransactionFileFacts<'a>, local: &str) -> Option<&'a ImportedBinding> {
    tf.imported_bindings
        .iter()
        .chain(tf.value_flow.commonjs_imported_bindings.iter())
        .find(|b| !b.is_type_only && b.local == local)
}

fn split_export(export: &str) -> (&str, Option<&str>) {
    export
        .split_once('.')
        .map_or((export, None), |(h, r)| (h, Some(r)))
}

fn project_export(local: &str, rest: Option<&str>) -> Option<String> {
    match (local, rest) {
        ("*", Some(r)) => Some(r.to_owned()),
        ("*", None) => None,
        (name, Some(r)) => Some(format!("{name}.{r}")),
        (name, None) => Some(name.to_owned()),
    }
}

fn project_imported(imp: &ImportedBinding, rest: Option<&str>) -> Option<String> {
    match (imp.kind, rest) {
        (ImportedBindingKind::Namespace, Some(r)) => Some(r.to_owned()),
        (ImportedBindingKind::Namespace, None) => None,
        (_, Some(r)) => Some(format!("{}.{r}", imp.imported)),
        (_, None) => Some(imp.imported.clone()),
    }
}

pub(super) fn resolve_imported_expr<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    expr: &ValueExpression,
) -> Option<ResolvedApi> {
    let mut parts = Vec::new();
    let mut cur = expr;
    while let ValueExpression::Member(inner, prop) = cur {
        parts.push(prop.as_str());
        cur = inner.as_ref();
    }
    let ValueExpression::Named {
        name,
        scope: None | Some(0),
        ..
    } = cur
    else {
        return None;
    };
    let binding = env.imports.get(name.as_str())?;
    parts.reverse();
    let suffix = (!parts.is_empty()).then(|| parts.join("."));
    resolve_binding_api(env.ctx, env.file, binding, suffix.as_deref(), |m, e| {
        env.ctx.targets.publishers.contains(&(m, e))
    })
}

pub(super) fn publisher_typed_params<'a, H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    file: &Path,
    file_facts: TransactionFileFacts<'a>,
) -> FxHashSet<(usize, &'a str)> {
    file_facts
        .value_flow
        .parameters
        .iter()
        .filter(|p| {
            matches!(&p.type_reference, Some(ValueType::Reference(name)) if {
                let root = name.split_once('.').map_or(name.as_str(), |(root, _)| root);
                file_facts.imported_bindings.iter().any(|b| {
                    b.local == root
                        && binding_reaches_module(ctx, file, b, &ctx.targets.publisher_modules)
                })
            })
        })
        .map(|p| (p.scope, p.name.as_str()))
        .collect()
}
