use super::{AttributeUsage, Import};
use std::{collections::BTreeSet, ops::Range};
use tree_sitter::Node;

// Bind each spelling independently. For example an alias for Fact has no
// bearing on finding FactAttribute in an imported namespace.
pub(super) fn candidates(
    usage: &AttributeUsage,
    local: &[(Range<usize>, Import)],
    globals: &[Import],
) -> BTreeSet<String> {
    let visible = local
        .iter()
        .filter(|(scope, _)| scope.contains(&usage.offset))
        .map(|(scope, import)| (scope.len(), import))
        .chain(globals.iter().map(|import| (usize::MAX, import)));
    let mut targets = BTreeSet::new();
    let suffix = (!usage.verbatim).then(|| format!("{}Attribute", usage.name));
    for name in std::iter::once(usage.name.as_str()).chain(suffix.as_deref()) {
        if name.starts_with("global::") {
            targets.insert(name.to_owned());
            continue;
        }
        let head = name.split(['.', ':']).next().unwrap_or_default();
        let bindings = visible
            .clone()
            .filter(|(_, import)| import.alias.as_deref() == Some(head));
        if let Some(scope) = bindings.clone().map(|(size, _)| size).min() {
            // Static fallback can admit competing aliases. A speculative
            // global must never hide a runnable spelling by file sort order.
            let tail = name[head.len()..].replace("::", ".");
            let mut definite = false;
            for (_, import) in bindings.filter(|(size, _)| *size == scope) {
                definite |= !import.speculative;
                targets.insert(format!("{}{tail}", import.target));
            }
            if definite {
                continue;
            }
        }
        // Keep source spellings for projects with implicit SDK imports.
        targets.insert(name.to_owned());
        for (_, import) in visible.clone().filter(|(_, import)| import.alias.is_none()) {
            targets.insert(format!("{}.{name}", import.target));
        }
    }
    targets
}

fn short_form(name: &str) -> &str {
    let name = name.strip_prefix("global::").unwrap_or(name);
    name.strip_suffix("Attribute").unwrap_or(name)
}

fn is_xunit(name: &str) -> bool {
    matches!(
        short_form(name),
        "Fact" | "Theory" | "Xunit.Fact" | "Xunit.Theory"
    )
}

pub(super) fn method_owner(attribute: Node<'_>, source: &str) -> Option<String> {
    let method = attribute.parent()?.parent()?;
    let class = method.parent()?.parent()?;
    if class.kind() != "class_declaration" {
        return None;
    }
    let name = super::identifier(&source[class.child_by_field_name("name")?.byte_range()]);
    name.chars()
        .all(|c| c.is_alphanumeric() || c == '_')
        .then(|| name.to_owned())
}

pub(super) fn shared_setup(targets: &BTreeSet<String>) -> Option<&'static str> {
    targets.iter().find_map(
        |target| match short_form(target).rsplit(['.', ':']).next()? {
            "SetUpFixture" => Some("NUnit setup can affect other classes"),
            "AssemblyInitialize" | "AssemblyCleanup" => {
                Some("MSTest assembly hooks can affect other classes")
            }
            _ => None,
        },
    )
}

pub(super) fn is_test(raw: &str) -> bool {
    let name = short_form(raw);
    is_xunit(raw)
        || matches!(
            name.strip_prefix("NUnit.Framework.").unwrap_or(name),
            "Test" | "TestCase" | "TestCaseSource" | "Theory"
        )
        || matches!(
            name.strip_prefix("Microsoft.VisualStudio.TestTools.UnitTesting.")
                .unwrap_or(name),
            "TestMethod" | "DataTestMethod" | "STATestMethod"
        )
}

pub(in super::super) fn resolve_project_attributes(facts: &mut super::super::DotnetFactMap) {
    // Linked sources can run in any compiling project. Keep pending names
    // available for every membership and only ever clear the support flag.
    for (project, paths) in &facts.files_by_project {
        let owner = facts.projects.get(project);
        let mut globals: Vec<_> = paths
            .iter()
            .filter_map(|path| facts.files.get(path))
            .flat_map(|file| {
                file.attributes
                    .globals
                    .iter()
                    .filter_map(move |import| super::conditions::active(import, owner, &file.path))
            })
            .collect();
        if let Some(owner) = owner {
            globals.extend(owner.usings.iter().map(|target| Import {
                conditions: Vec::new(),
                speculative: false,
                alias: None,
                target: target.clone(),
            }));
        }
        let bases: std::collections::HashSet<_> = paths
            .iter()
            .filter_map(|path| facts.files.get(path))
            .flat_map(|file| file.attributes.possible_bases.iter().cloned())
            .collect();
        for path in paths {
            if let Some(file) = facts.files.get_mut(path) {
                super::resolve_pending(file, &globals);
                if file.test_classes.iter().any(|name| bases.contains(name)) {
                    file.filter_blocker
                        .get_or_insert("Inherited tests may run under another class");
                }
            }
        }
    }
}
