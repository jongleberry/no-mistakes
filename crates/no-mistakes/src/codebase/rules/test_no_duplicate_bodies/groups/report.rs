use super::{Member, Report, RuleFinding};
use crate::codebase::rules::test_no_duplicate_bodies::{baseline, RULE_ID};

impl Report<'_> {
    pub(super) fn push(&mut self, kind: &str, anchor: &Member<'_>, group: &[&Member<'_>]) {
        let locations = group
            .iter()
            .map(|member| {
                let file = member
                    .location
                    .as_ref()
                    .map_or(member.file.as_ref(), |project| project.display.as_str());
                let location = format!("{file}:{}", member.body.line);
                match &member.body.title {
                    Some(title) => format!("{title:?} at {location}"),
                    None => location,
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let guidance = self
            .message
            .unwrap_or("Merge these cases into one test or make each assert something different.");
        let finding = RuleFinding {
            rule: RULE_ID.into(),
            file: anchor.file.to_string(),
            line: anchor.body.line,
            message: format!("{kind}: {locations}. {guidance}"),
            import: None,
            target: None,
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        };
        if let Some(identities) = self.identities {
            baseline::remember(identities, &finding, kind, anchor, group);
        }
        self.findings.push(finding);
    }
}
