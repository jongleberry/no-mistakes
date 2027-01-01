use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::codebase::missing_paths::{
    classify_missing_paths, not_a_file, DELETED_EARLIER_FILE, UNKNOWN_CHANGED_FILE,
};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::tests::Warning;
use std::path::{Path, PathBuf};

pub(super) const SYMBOL_WARNING: &str = "unresolved-entrypoint-symbol";
pub(super) const UNSUPPORTED_SYMBOL: &str = "unsupported-entrypoint-symbol";

pub enum SymbolScope<'a> {
    Framework,
    Graph(&'a DepGraph),
    Disabled,
}

/// A structured file name can itself contain '#', even when no export was supplied.
pub fn parse(raw: &str, structured: Option<&String>) -> (PathBuf, Option<String>) {
    match structured {
        Some(symbol) => (raw.into(), (!symbol.is_empty()).then(|| symbol.clone())),
        None => no_mistakes_core::codebase::dependencies::parse_entrypoint(raw),
    }
}

/// Whole-file entrypoints can name setup or storage files. A single export cannot.
pub fn entry_files<'a>(
    root: &'a Path,
    inputs: &'a [String],
    symbols: &'a [Option<String>],
) -> impl Iterator<Item = PathBuf> + 'a {
    entries(root, inputs, symbols).filter_map(|(file, symbol)| symbol.is_none().then_some(file))
}

/// Keep the file even for a symbol seed when checking what traversal may have missed.
pub(crate) fn seed_files<'a>(
    root: &'a Path,
    args: &'a no_mistakes_core::tests::PlanArgs,
) -> impl Iterator<Item = PathBuf> + 'a {
    entries(root, &args.entrypoints, &args.entrypoint_symbols).map(|(file, _)| file)
}

fn entries<'a>(
    root: &'a Path,
    inputs: &'a [String],
    symbols: &'a [Option<String>],
) -> impl Iterator<Item = (PathBuf, Option<String>)> + 'a {
    inputs.iter().enumerate().map(move |(index, raw)| {
        let (file, symbol) = parse(raw, symbols.get(index).and_then(Option::as_ref));
        (
            normalize_path(&no_mistakes_core::config::resolve(root, &file)),
            symbol,
        )
    })
}

/// A missing seed can still select tests through a deleted import or setup.
/// Keep those tests and report the input alongside the result.
pub fn warnings(
    root: &Path,
    files: &[String],
    symbols: &[Option<String>],
    scope: SymbolScope<'_>,
    base: Option<&str>,
) -> Result<Vec<Warning>> {
    let entries = entries(root, files, symbols).collect::<Vec<_>>();
    let missing = classify_missing_paths(root, entries.iter().map(|(file, _)| file.clone()), base)?;
    let mut warnings = Vec::new();
    for (path, symbol) in entries {
        let file = relative_slash_path(root, &path);
        if missing.unknown.contains(&path)
            || missing.warned.get(&path) == Some(&UNKNOWN_CHANGED_FILE)
        {
            warnings.push(Warning::unknown_changed_file(file));
        } else if let Some(symbol) = symbol {
            let graph = match scope {
                SymbolScope::Disabled => continue,
                SymbolScope::Framework => {
                    warnings.push(Warning {
                        r#type: UNSUPPORTED_SYMBOL.into(),
                        message: format!(
                            "framework plans do not trace `{file}#{symbol}`; use tests impact --symbols"
                        ),
                        file,
                        line: None,
                    });
                    continue;
                }
                SymbolScope::Graph(graph) => graph,
            };
            let node = NodeId::symbol(&path, symbol.clone());
            // An export has a file-to-symbol edge even with no consumers. A
            // removed export can also remain reachable through its importers.
            if !graph.has_reverse_node(&node)
                && graph.dependencies_of_node(&node).is_none()
                && path.is_file()
            {
                warnings.push(Warning {
                    r#type: SYMBOL_WARNING.into(),
                    message: format!("no symbol node for `{file}#{symbol}` in the test graph"),
                    file,
                    line: None,
                });
            }
        }
    }
    Ok(warnings)
}

/// Live explanations have no warning field. Do this only after the planner
/// has had the chance to explain a deletion or report a project failure.
#[doc(hidden)]
pub fn check_live_why(root: &Path, args: &no_mistakes_core::tests::WhyArgs) -> Result<()> {
    let inputs = std::iter::once(&args.test).chain(args.changed.iter());
    let paths = inputs
        .clone()
        .map(|raw| normalize_path(&no_mistakes_core::config::resolve(root, raw)));
    let missing = classify_missing_paths(root, paths.clone(), None)?;
    for (raw, path) in inputs.zip(paths) {
        if missing.unknown.contains(&path)
            || missing
                .warned
                .get(&path)
                .is_some_and(|detail| *detail != DELETED_EARLIER_FILE)
        {
            return Err(not_a_file(raw));
        }
    }
    Ok(())
}
