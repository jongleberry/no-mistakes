use super::{project, Ctx, LANGUAGES};
use crate::codebase::rules::RuleFinding;
use std::path::PathBuf;

pub(super) fn unmatched(
    languages: &[String],
    files: &[(PathBuf, &'static str)],
    ctx: &Ctx<'_>,
) -> Vec<RuleFinding> {
    languages
        .iter()
        .filter_map(|language| {
            let (_, extensions) = LANGUAGES.iter().find(|(id, _)| id == language)?;
            let matched = files
                .iter()
                .any(|(_, extension)| extensions.contains(extension));
            (!matched).then(|| project(&format!("{language} roots"), None, "", ctx))
        })
        .flatten()
        .collect()
}
