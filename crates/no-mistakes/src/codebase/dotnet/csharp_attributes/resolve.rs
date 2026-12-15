use super::{Import, MethodAttribute};
use std::{collections::BTreeSet, ops::Range};

// Bind each spelling independently. For example an alias for Fact has no
// bearing on finding FactAttribute in an imported namespace.
pub(super) fn candidates(
    usage: &MethodAttribute,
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
