//! Match each scanned file's imports and render sites against the target.

use super::link::Linker;
use crate::codebase::ts_source::facts::react_analysis::usages::{RawCallsite, UsageFileFacts};
use crate::imports::relative_string;
use crate::react_traits::report::types::Callsite;
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The callsites of the target, and the files that import it.
pub(super) fn matches(
    root: &Path,
    files: &[(&PathBuf, &UsageFileFacts)],
    linker: &Linker<'_>,
) -> (Vec<Callsite>, BTreeSet<String>) {
    let observer = crate::diagnostics::current();
    let hits: Vec<(Vec<Callsite>, Option<String>)> = files
        .par_iter()
        .map(|(file, facts)| {
            crate::diagnostics::with_observer(observer.clone(), || {
                file_matches(root, file, facts, linker)
            })
        })
        .collect();
    let mut callsites = Vec::new();
    let mut importers = BTreeSet::new();
    for (found, importer) in hits {
        callsites.extend(found);
        importers.extend(importer);
    }
    callsites.sort_by(|a, b| (a.file.as_str(), a.line).cmp(&(b.file.as_str(), b.line)));
    (callsites, importers)
}

fn file_matches(
    root: &Path,
    file: &Path,
    facts: &UsageFileFacts,
    linker: &Linker<'_>,
) -> (Vec<Callsite>, Option<String>) {
    // Every import is followed, so `incompleteFiles` does not depend on which
    // import matched first.
    // One resolution per source in this file, shared by import and JSX matches.
    let mut modules = crate::fx::FxHashMap::default();
    let mut imports_target = false;
    for (specifier, name) in &facts.imports {
        let module = modules
            .entry(specifier.as_str())
            .or_insert_with(|| linker.lookup.module(specifier, file));
        if let Some(path) = module {
            imports_target |= linker.answer(path.clone(), name, None, true).is_some();
        }
    }
    let mut callsites = Vec::new();
    for callsite in &facts.callsites {
        if let Some(component) = component(file, callsite, linker, &modules) {
            callsites.push(Callsite {
                file: relative_string(root, file),
                line: callsite.line,
                component,
                props: callsite.props.clone(),
                has_spread: callsite.has_spread,
            });
        }
    }
    let importer = imports_target.then(|| relative_string(root, file));
    (callsites, importer)
}

/// The export of the target that a render site names, when it renders it.
fn component(
    file: &Path,
    callsite: &RawCallsite,
    linker: &Linker<'_>,
    modules: &crate::fx::FxHashMap<&str, Option<PathBuf>>,
) -> Option<String> {
    let name = &callsite.exported_name;
    if callsite.module == file {
        let local = super::helpers::same_path(file, linker.target)
            && super::helpers::callsite_symbol_matches(name, linker.symbol);
        return local.then(|| name.clone());
    }
    let specifier = callsite.module.to_str()?;
    let member = callsite.member.as_deref();
    let module = modules
        .get(specifier)
        .cloned()
        .unwrap_or_else(|| linker.lookup.module(specifier, file))?;
    let through_namespace = linker.answer(module, name, member, false)?;
    Some(match member {
        Some(member) if through_namespace => member.to_string(),
        _ => name.clone(),
    })
}
