use super::resolve::{candidates, is_test, name_suggests_test, simple_name};
use super::{attribute_name, identifier, AttributeUsage, Import};
use crate::codebase::dotnet::DotnetFactMap;
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use tree_sitter::Node;

// A class's own base list, each entry spelled so aliases bind like attributes.
pub(super) fn class_bases(class: Node<'_>, source: &str) -> Option<(String, Vec<AttributeUsage>)> {
    let name = identifier(&source[class.child_by_field_name("name")?.byte_range()]);
    let mut cursor = class.walk();
    let list = class
        .named_children(&mut cursor)
        .find(|child| child.kind() == "base_list")?;
    let mut cursor = list.walk();
    let bases = list
        .named_children(&mut cursor)
        .filter(|base| !base.is_extra() && base.kind() != "argument_list")
        .map(|base| {
            let mut name = attribute_name(base, source);
            name.truncate(name.find(['<', '(']).unwrap_or(name.len()));
            AttributeUsage {
                owner: None,
                offset: base.start_byte(),
                name,
                verbatim: true,
            }
        })
        .collect();
    Some((name.to_owned(), bases))
}

// For each project, the names of the repository test attributes it can use: the
// ones declared by itself or by a project it references. A base name binds the
// same way, from the project that declares the deriving class.
pub(super) fn test_attributes<'a>(
    facts: &DotnetFactMap,
    globals: &BTreeMap<&'a PathBuf, Vec<Import>>,
    scopes: &BTreeMap<&'a PathBuf, BTreeSet<PathBuf>>,
) -> BTreeMap<&'a PathBuf, FxHashSet<String>> {
    let mut found = Vec::new();
    // Base name to the classes, and their projects, that derive from it.
    let mut derived: FxHashMap<String, Vec<(&PathBuf, &str)>> = fx_map();
    for (&project, globals) in globals {
        let files = facts.files_by_project[project]
            .iter()
            .filter_map(|path| facts.files.get(path));
        for file in files {
            for (class, bases) in &file.attributes.class_bases {
                let class = simple_name(class);
                for base in bases {
                    for target in candidates(base, &file.attributes.local, globals) {
                        let base = simple_name(&target);
                        // A base class is spelled in full, so the suffix tells a
                        // package's `SkippableFactAttribute` from a base test class.
                        if is_test(&target)
                            || matches!(base, "ITestBuilder" | "ISimpleTestBuilder")
                            || target.ends_with("Attribute") && name_suggests_test(&target)
                        {
                            found.push((project, class));
                        } else {
                            derived
                                .entry(base.to_owned())
                                .or_default()
                                .push((project, class));
                        }
                    }
                }
            }
        }
    }
    let mut declared: FxHashMap<&PathBuf, FxHashSet<&str>> = fx_map();
    while let Some((project, name)) = found.pop() {
        if declared.entry(project).or_default().insert(name) {
            found.extend(
                derived
                    .get(name)
                    .into_iter()
                    .flatten()
                    .filter(|(user, _)| scopes[user].contains(project)),
            );
        }
    }
    scopes
        .iter()
        .map(|(&project, scope)| {
            let names = scope
                .iter()
                .filter_map(|project| declared.get(project))
                .flatten()
                .map(|name| name.to_string())
                .collect();
            (project, names)
        })
        .collect()
}
