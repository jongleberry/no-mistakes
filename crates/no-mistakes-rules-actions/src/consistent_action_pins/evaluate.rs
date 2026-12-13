use super::candidates::{
    build_candidates, format_pin_list, select_target, target_reason, ShaCandidate,
};
use super::{ActionPin, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;

pub fn evaluate_pins(pins: Vec<ActionPin>) -> Vec<RuleFinding> {
    evaluate_pins_with_suppression(pins, false)
}

pub fn evaluate_pins_with_suppression(
    pins: Vec<ActionPin>,
    emit_suppressed_mismatches: bool,
) -> Vec<RuleFinding> {
    let mut by_action: BTreeMap<String, Vec<ActionPin>> = BTreeMap::new();
    for pin in pins {
        by_action.entry(pin.action.clone()).or_default().push(pin);
    }
    let mut findings = Vec::new();
    for (action, mut action_pins) in by_action {
        sort_pins(&mut action_pins);
        let (suppressed, unsuppressed): (Vec<ActionPin>, Vec<ActionPin>) =
            action_pins.into_iter().partition(|pin| pin.suppressed);
        if unsuppressed.is_empty() {
            if emit_suppressed_mismatches {
                emit_all_suppressed(&action, &suppressed, &mut findings);
            }
            continue;
        }
        let candidates = build_candidates(&unsuppressed);
        let target = select_target(&candidates);
        if candidates.len() > 1 {
            let reason = target_reason(target, &candidates, unsuppressed.len());
            let summary = format_pin_list(&unsuppressed);
            for pin in unsuppressed.iter().filter(|pin| pin.sha != target.sha) {
                findings.push(mismatch_finding(
                    &action,
                    pin,
                    candidates.len(),
                    target.sha,
                    &reason,
                    &summary,
                ));
            }
        }
        if emit_suppressed_mismatches {
            emit_suppressed_against_target(
                &action,
                &unsuppressed,
                &suppressed,
                &candidates,
                target.sha,
                &mut findings,
            );
        }
    }
    findings.sort_by(|left, right| {
        left.file
            .cmp(&right.file)
            .then(left.line.cmp(&right.line))
            .then(left.message.cmp(&right.message))
    });
    findings
}

fn sort_pins(pins: &mut [ActionPin]) {
    pins.sort_by(|left, right| {
        left.file
            .cmp(&right.file)
            .then(left.line.cmp(&right.line))
            .then(left.sha.cmp(&right.sha))
            .then(left.version_comment.cmp(&right.version_comment))
    });
}

fn emit_all_suppressed(action: &str, suppressed: &[ActionPin], out: &mut Vec<RuleFinding>) {
    let candidates = build_candidates(suppressed);
    if candidates.len() <= 1 {
        return;
    }
    let target = select_target(&candidates);
    let reason = target_reason(target, &candidates, suppressed.len());
    let summary = format_pin_list(suppressed);
    for pin in suppressed {
        out.push(mismatch_finding(
            action,
            pin,
            candidates.len(),
            target.sha,
            &reason,
            &summary,
        ));
    }
}

fn emit_suppressed_against_target(
    action: &str,
    unsuppressed: &[ActionPin],
    suppressed: &[ActionPin],
    candidates: &[ShaCandidate<'_>],
    target_sha: &str,
    out: &mut Vec<RuleFinding>,
) {
    for pin in suppressed.iter().filter(|pin| pin.sha != target_sha) {
        let mut combined = unsuppressed.to_vec();
        combined.push(pin.clone());
        sort_pins(&mut combined);
        let extra = usize::from(candidates.iter().all(|c| c.sha != pin.sha));
        out.push(mismatch_finding(
            action,
            pin,
            candidates.len() + extra,
            target_sha,
            "suppressed pin differs from unsuppressed target",
            &format_pin_list(&combined),
        ));
    }
}

fn mismatch_finding(
    action: &str,
    pin: &ActionPin,
    sha_count: usize,
    target_sha: &str,
    reason: &str,
    summary: &str,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: pin.file.clone(),
        line: pin.line,
        message: format!(
            "`{action}` is pinned to {sha_count} different SHAs; standardize on `{target_sha}` ({reason}). Pins: {summary}"
        ),
        import: None,
        target: None,
    }
}
