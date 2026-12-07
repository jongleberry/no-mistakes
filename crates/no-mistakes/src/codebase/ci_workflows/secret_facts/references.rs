use super::Reference;

pub(super) fn collect(text: &str, bare: bool, line: usize) -> Vec<Reference> {
    no_mistakes_rules_actions::secret_references::collect(text, bare)
        .into_iter()
        .map(|reference| Reference {
            name: reference.name,
            line: line + reference.line_offset,
        })
        .collect()
}
