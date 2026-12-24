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
    let importer = facts
        .imports
        .iter()
        .any(|(specifier, name)| linker.imports(specifier, name, file))
        .then(|| relative_string(root, file));
    let callsites = facts
        .callsites
        .iter()
        .filter_map(|callsite| {
            Some(Callsite {
                file: relative_string(root, file),
                line: callsite.line,
                component: component(file, callsite, linker)?,
                props: callsite.props.clone(),
                has_spread: callsite.has_spread,
            })
        })
        .collect();
    (callsites, importer)
}

/// The export of the target that a render site names, when it renders it.
fn component(file: &Path, callsite: &RawCallsite, linker: &Linker<'_>) -> Option<String> {
    let name = &callsite.exported_name;
    if callsite.module == file {
        let local = super::helpers::same_path(file, linker.target)
            && super::helpers::callsite_symbol_matches(name, linker.symbol);
        return local.then(|| name.clone());
    }
    let member = callsite.member.as_deref();
    let through_namespace = linker.renders(callsite.module.to_str()?, name, member, file)?;
    Some(match member {
        Some(member) if through_namespace => member.to_string(),
        _ => name.clone(),
    })
}
