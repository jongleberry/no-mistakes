use super::Import;
use crate::codebase::dotnet::DotnetProjectFacts;

pub(super) fn active(
    import: &Import,
    owner: Option<&DotnetProjectFacts>,
    path: &std::path::Path,
) -> Option<Import> {
    let mut import = import.clone();
    import.speculative = owner.is_some_and(|project| project.speculative_files.contains(path));
    for (expression, positive) in &import.conditions {
        let known = match expression.as_str() {
            "true" => Some(true),
            "false" => Some(false),
            "" => None,
            // Build targets can add symbols after MSBuild evaluation.
            name => owner
                .and_then(|p| p.defines.as_ref())
                .and_then(|symbols| symbols.contains(name).then_some(true)),
        };
        match known {
            Some(value) if value != *positive => return None,
            None => import.speculative = true,
            _ => {}
        }
    }
    Some(import)
}
