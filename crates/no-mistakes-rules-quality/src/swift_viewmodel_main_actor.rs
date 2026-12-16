use no_mistakes_rule_kernel::finding::RuleFinding;

pub const RULE_ID: &str = "swift-viewmodel-main-actor";

pub const DEFAULT_MESSAGE: &str =
    "ViewModel classes must be @MainActor so UI state is not mutated off the main actor";
pub const DEFAULT_SUFFIX: &str = "ViewModel";
pub const DEFAULT_ATTRIBUTE: &str = "MainActor";

/// Class facts projected from the Swift frontend. Names borrow the masked source.
pub struct ClassDeclaration<'a> {
    pub name: &'a str,
    pub line: usize,
    pub attributes: Vec<&'a str>,
}

pub fn evaluate<'a>(
    file: &str,
    classes: impl Iterator<Item = ClassDeclaration<'a>>,
    suffix: &str,
    attribute: &str,
    message: &str,
) -> Vec<RuleFinding> {
    classes
        .filter(|class| class.name.ends_with(suffix) && !class.attributes.contains(&attribute))
        .map(|class| RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_owned(),
            file: file.to_owned(),
            line: class.line,
            message: message.to_owned(),
            import: None,
            target: None,
        })
        .collect()
}

#[cfg(test)]
mod tests;
