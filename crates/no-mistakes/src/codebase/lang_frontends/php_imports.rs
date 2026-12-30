use super::super::facts::{LangFactMap, SubjectSymbols};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) type Declarations = BTreeMap<String, Vec<(Option<String>, PathBuf)>>;

pub(crate) struct PhpTreeFacts {
    pub(super) routes: super::routes::Details,
    pub(super) diagnostics: Vec<(usize, String)>,
    pub(crate) names: Box<SubjectSymbols>,
    pub(crate) declarations: DeclarationLines,
}

pub(crate) fn extract_tree_facts(
    path: &Path,
    root: tree_sitter::Node<'_>,
    source: &str,
) -> PhpTreeFacts {
    let names = Box::new(super::super::correspondence_symbols::php_symbols(
        root, source,
    ));
    let masked = super::super::syntax_mask::php_from_root(root, source);
    let declarations = php_classes(&masked);
    let mut file = super::LangFileFacts {
        path: path.to_owned(),
        php_names: Some(names),
        ..Default::default()
    };
    let routes = super::routes::from_tree(root, source, &mut file);
    PhpTreeFacts {
        routes,
        diagnostics: file.route_diagnostics,
        names: file.php_names.expect("PHP symbols"),
        declarations,
    }
}

pub(super) fn take_or_parse(
    path: &Path,
    source: &str,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Option<PhpTreeFacts> {
    if !path.extension().is_some_and(|ext| ext == "php") {
        return None;
    }
    if let Some(facts) = sources.take_php_tree_facts(path) {
        return Some(facts);
    }
    let tree = sources.existing_queue_tree(path).or_else(|| {
        #[cfg(any(test, feature = "test-support"))]
        crate::ast::record_parse_path(path);
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_php::LANGUAGE_PHP.into())
            .expect("bundled PHP grammar matches the tree-sitter ABI");
        parser.parse(source, None)
    })?;
    Some(extract_tree_facts(path, tree.root_node(), source))
}

/// A class import is absolute even inside a namespace. The general symbol
/// index also stores short names for queries, so it cannot answer this lookup.
pub(super) fn declarations(facts: &LangFactMap) -> Declarations {
    collect_declarations(facts, |names| &names.declarations)
}

fn collect_declarations(
    facts: &LangFactMap,
    select: impl Fn(&SubjectSymbols) -> &std::collections::BTreeSet<String>,
) -> Declarations {
    let mut declarations = BTreeMap::new();
    for file in facts.files.values() {
        if let Some(names) = &file.php_names {
            for name in select(names) {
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
    let function_decls = collect_declarations(facts, |names| &names.php_function_declarations);
    let const_decls = collect_declarations(facts, |names| &names.php_const_declarations);
    for file in facts.files.values_mut() {
        let Some(names) = &file.php_names else {
            continue;
        };
        let resolved = targets(&file.package, &names.php_imports, declarations)
            .chain(targets(
                &file.package,
                &names.php_function_imports,
                &function_decls,
            ))
            .chain(targets(
                &file.package,
                &names.php_const_imports,
                &const_decls,
            ));
        file.resolved_imports
            .extend(resolved.filter(|path| *path != &file.path).cloned());
    }
}

// A bootstrap can select any exact local declaration. A shared service
// file uses the package loading it, which may differ from its owner.
pub(super) fn targets<'a>(
    package: &'a Option<String>,
    names: impl IntoIterator<Item = &'a String> + 'a,
    declarations: &'a Declarations,
) -> impl Iterator<Item = &'a PathBuf> {
    names
        .into_iter()
        .filter_map(move |name| declarations.get(name))
        .flat_map(move |matches| {
            let local = matches.iter().any(|(app, _)| app == package);
            matches
                .iter()
                .filter(move |(app, _)| !local || app == package)
                .map(|(_, path)| path)
        })
}

use super::{named_declarations, php_class_re, php_namespace_re, DeclarationLines};
pub(super) fn php_classes(source: &str) -> DeclarationLines {
    let namespace = php_namespace_re()
        .captures(source)
        .and_then(|cap| cap.get(1))
        .map(|m| m.as_str().replace('\\', "."));
    let mut names = named_declarations(source, php_class_re());
    if let Some(namespace) = namespace {
        let qualified: Vec<_> = names
            .iter()
            .map(|(name, line)| (format!("{namespace}.{name}"), *line))
            .collect();
        names.extend(qualified);
    }
    names
}
