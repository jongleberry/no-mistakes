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

pub(super) fn simple_name(name: &str) -> &str {
    let name = short_form(name);
    name.rsplit(['.', ':']).next().unwrap_or(name)
}

// The class an attribute belongs to: its own, or that of its method.
pub(super) fn owner_class(attribute: Node<'_>, source: &str) -> Option<String> {
    let member = attribute.parent()?.parent()?;
    let class = match member.kind() {
        "class_declaration" => member,
        _ => member.parent()?.parent()?,
    };
    if class.kind() != "class_declaration" {
        return None;
    }
    let name = super::identifier(&source[class.child_by_field_name("name")?.byte_range()]);
    name.chars()
        .all(|c| c.is_alphanumeric() || c == '_')
        .then(|| name.to_owned())
}

pub(super) fn shared_setup(targets: &BTreeSet<String>) -> Option<&'static str> {
    targets.iter().find_map(|target| match simple_name(target) {
        "SetUpFixture" => Some("NUnit setup can affect other classes"),
        "AssemblyInitialize" | "AssemblyCleanup" => {
            Some("MSTest assembly hooks can affect other classes")
        }
        _ => None,
    })
}

// A package attribute named like a test, such as `SkippableFact`. The word must
// start a PascalCase part, so `Latest` and `Artifact` do not count.
pub(super) fn name_suggests_test(target: &str) -> bool {
    let name = simple_name(target);
    // `BeforeAfterTest` is xUnit's hook around a test, not a test.
    name != "BeforeAfterTest"
        && ["Fact", "Theory", "Test", "TestCase", "TestMethod"]
            .iter()
            .any(|word| name.len() > word.len() && name.ends_with(word))
}

pub(super) fn is_test(raw: &str) -> bool {
    let name = short_form(raw);
    // `Property` alone is ambiguous: NUnit has one that is not a test.
    is_xunit(raw)
        || matches!(name, "FsCheck.Xunit.Property" | "FsCheck.NUnit.Property")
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
