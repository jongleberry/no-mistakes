use super::{CallerFindings, RuleFinding};

#[test]
fn groups_prefer_direct_evidence_then_message_then_first_occurrence() {
    let mut all = CallerFindings::default();
    for (line, indirect, message) in [
        (1, true, "a"),
        (2, false, "z"),
        (3, false, "b"),
        (4, false, "b"),
    ] {
        let finding = RuleFinding {
            rule: super::super::RULE_ID.to_owned(),
            file: "scan.mts".into(),
            line,
            message: message.into(),
            import: None,
            target: None,
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        };
        let mut group = CallerFindings::default();
        group.insert((finding.file.clone().into(), 42), (indirect, finding));
        all.merge(group);
    }
    assert_eq!(all.into_findings().map(|f| f.line).collect::<Vec<_>>(), [3]);
}
