use super::super::facts::{LangFactMap, SubjectSymbols};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) type Declarations = BTreeMap<String, Vec<(Option<String>, PathBuf)>>;

pub(super) fn parse(path: &Path, source: &str) -> Option<Box<SubjectSymbols>> {
    if !path.extension().is_some_and(|ext| ext == "php") {
        return None;
    }
    #[cfg(any(test, feature = "test-support"))]
    crate::ast::record_parse_path(path);
    super::super::correspondence_symbols::php(source).map(Box::new)
}

/// A class import is absolute even inside a namespace. The general symbol
/// index also stores short names for queries, so it cannot answer this lookup.
pub(super) fn declarations(facts: &LangFactMap) -> Declarations {
    let mut declarations = BTreeMap::new();
    for file in facts.files.values() {
        if let Some(names) = &file.php_names {
            for name in &names.declarations {
                declarations
                    .entry(name.clone())
                    .or_insert_with(Vec::new)
                    .push((file.package.clone(), file.path.clone()));
            }
        }
    }
    declarations
}

pub(super) fn link(facts: &mut LangFactMap, declarations: &Declarations) {
    for file in facts.files.values_mut() {
        let Some(names) = &file.php_names else {
            continue;
        };
        for targets in names
            .php_imports
            .iter()
            .filter_map(|name| declarations.get(name))
        {
            // A bootstrap can select one of several implementations of the
            // same class. Keep every exact local candidate in that case.
            let has_local = targets.iter().any(|(package, _)| package == &file.package);
            for (package, path) in targets {
                if (!has_local || package == &file.package) && path != &file.path {
                    file.resolved_imports.push(path.clone());
                }
            }
        }
    }
}
