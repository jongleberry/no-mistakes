use super::selection::Files;
use super::{project, Ctx, LANGUAGES};
use crate::codebase::rules::RuleFinding;

pub(super) fn unmatched(languages: &[String], rooted: &Files, ctx: &Ctx<'_>) -> Vec<RuleFinding> {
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
