use super::SuiteOptions;

// Keep unresolved imports until linking. Flatten repeated aliases so a chain
// of spreads cannot double the amount of stored evidence at every step.
pub(super) fn combine(
    left: SuiteOptions,
    right: SuiteOptions,
    mut conditional: bool,
) -> SuiteOptions {
    use super::SuiteOptions::Combined;
    let mut parts = Vec::new();
    for item in [left, right] {
        let values = match item {
            Combined {
                parts,
                conditional: choice,
            } => {
                conditional |= choice;
                parts
            }
            other => vec![other],
        };
        for value in values {
            // Only the last occurrence determines spread precedence.
            parts.retain(|part| part != &value);
            parts.push(value);
        }
    }
    Combined { parts, conditional }
}
