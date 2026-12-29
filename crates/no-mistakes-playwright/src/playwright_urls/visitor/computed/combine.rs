use super::SuiteOptions;

// Only flatten like operations. A choice inside a spread must resolve
// before the next property, and an object inside a choice is one arm.
pub(super) fn combine(left: SuiteOptions, right: SuiteOptions, conditional: bool) -> SuiteOptions {
    use super::SuiteOptions::Combined;
    let mut parts = Vec::new();
    for item in [left, right] {
        let values = match item {
            Combined {
                parts,
                conditional: choice,
            } if choice == conditional => parts,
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
