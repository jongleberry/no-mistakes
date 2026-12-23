//! Match each scanned file's imports and render sites against the target.

use super::link::Linker;
use crate::codebase::ts_source::facts::react_analysis::usages::UsageFileFacts;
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
        .filter(|callsite| {
            if callsite.module == file {
                return super::helpers::same_path(file, linker.target)
                    && super::helpers::callsite_symbol_matches(
                        &callsite.exported_name,
                        linker.symbol,
                    );
            }
            callsite
                .module
                .to_str()
                .is_some_and(|specifier| linker.renders(specifier, &callsite.exported_name, file))
        })
        .map(|callsite| Callsite {
            file: relative_string(root, file),
            line: callsite.line,
            component: callsite.exported_name.clone(),
            props: callsite.props.clone(),
            has_spread: callsite.has_spread,
        })
        .collect();
    (callsites, importer)
}
