//! A static require can equally well load a Set. Only discard producer
//! candidates when the export is known to be ordinary or the loader is shadowed.
use crate::export_origin::{follow_export, ExportEnd, FollowKind};
use crate::extract::FileFacts;
use crate::extract_model::ProducerBinding;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) fn matches<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    binding: &ProducerBinding,
) -> bool {
    let ProducerBinding::Named(key) = binding else {
        return false;
    };
    if !key.starts_with("require:") {
        return false;
    }
    let Some((source, name)) = facts[path].string_imports.get(key) else {
        return false;
    };
    let Some(target) = resolver
        .resolve(source, path)
        .and_then(|file| remapper.remap(&file))
    else {
        return false;
    };
    if facts.get(&target).is_some_and(|file| {
        let ordinary = &file.forwarding.ordinary_exports;
        ordinary.contains("*") || ordinary.contains(name)
    }) {
        return true;
    }
    let found = follow_export(facts, resolver, remapper, &target, name, FollowKind::Value);
    let Some(ExportEnd::Origin(origin)) = found.end else {
        return false;
    };
    facts[&origin.file]
        .forwarding
        .ordinary_exports
        .contains(&origin.export)
}
