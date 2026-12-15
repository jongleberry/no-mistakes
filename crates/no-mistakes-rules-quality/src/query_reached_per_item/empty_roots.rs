use super::{project, Ctx, LANGUAGES};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::PathBuf;

pub fn unmatched(
    languages: &[String],
    rooted: &[(PathBuf, &str)],
    ctx: &Ctx<'_>,
) -> Vec<RuleFinding> {
    languages
        .iter()
        .filter_map(|language| {
            let (_, extensions) = LANGUAGES.iter().find(|(id, _)| id == language)?;
            let matched = rooted
                .iter()
                .any(|(_, extension)| extensions.contains(extension));
            (!matched).then(|| project(&format!("{language} roots"), None, "", ctx))
        })
        .flatten()
        .collect()
}
