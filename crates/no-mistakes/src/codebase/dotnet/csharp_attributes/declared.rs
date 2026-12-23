use super::resolve::{candidates, is_test, name_suggests_test, simple_name};
use super::{attribute_name, identifier, AttributeUsage, Import};
use crate::codebase::dotnet::DotnetFactMap;
use std::collections::{BTreeSet, HashMap, HashSet};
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

// Every project's global imports, once each. They are speculative because one
// project's alias must not hide the plain spelling another project means.
fn merged_globals(facts: &DotnetFactMap) -> Vec<Import> {
    let from_files = facts
        .files
        .values()
        .flat_map(|file| &file.attributes.globals)
        .map(|import| (import.alias.as_deref(), import.target.as_str()));
    let from_projects = facts
        .projects
        .values()
        .flat_map(|project| &project.usings)
        .map(|target| (None, target.as_str()));
    let distinct: BTreeSet<_> = from_files.chain(from_projects).collect();
    distinct
        .into_iter()
        .map(|(alias, target)| Import {
            conditions: Vec::new(),
            speculative: true,
            alias: alias.map(str::to_owned),
            target: target.to_owned(),
        })
        .collect()
}

// Names of repository classes that are test attributes. The declaring class may
// live in any configured project, and a name collision only widens the plan.
pub(super) fn test_attributes(facts: &DotnetFactMap) -> HashSet<String> {
    let globals = merged_globals(facts);
    let mut found = Vec::new();
    let mut derived: HashMap<String, Vec<String>> = HashMap::new();
    for file in facts.files.values() {
        for (class, bases) in &file.attributes.class_bases {
            let class = simple_name(class).to_owned();
            for base in bases {
                for target in candidates(base, &file.attributes.local, &globals) {
                    let base = simple_name(&target);
                    // A base class is spelled in full, so the suffix tells a
                    // package's `SkippableFactAttribute` from a base test class.
                    if is_test(&target)
                        || matches!(base, "ITestBuilder" | "ISimpleTestBuilder")
                        || target.ends_with("Attribute") && name_suggests_test(&target)
                    {
                        found.push(class.clone());
                    } else {
                        derived
                            .entry(base.to_owned())
                            .or_default()
                            .push(class.clone());
                    }
                }
            }
        }
    }
    let mut names = HashSet::new();
    while let Some(name) = found.pop() {
        if names.insert(name.clone()) {
            found.extend(derived.remove(&name).unwrap_or_default());
        }
    }
    names
}
