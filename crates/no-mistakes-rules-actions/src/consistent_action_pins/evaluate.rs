use super::parse::{parse_version_comment, VersionTag};
use super::{ActionPin, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::cmp::Ordering;
use std::collections::BTreeMap;

struct ShaCandidate<'a> {
    sha: &'a str,
    count: usize,
    best_version: Option<(VersionTag, &'a str)>,
    first_file: &'a str,
    first_line: usize,
}

pub fn evaluate_pins(pins: Vec<ActionPin>) -> Vec<RuleFinding> {
    let mut by_action: BTreeMap<String, Vec<ActionPin>> = BTreeMap::new();
    for pin in pins {
        by_action.entry(pin.action.clone()).or_default().push(pin);
    }
    let mut findings = Vec::new();
    for (action, mut action_pins) in by_action {
        action_pins.sort_by(|left, right| {
            left.file
                .cmp(&right.file)
                .then(left.line.cmp(&right.line))
                .then(left.sha.cmp(&right.sha))
                .then(left.version_comment.cmp(&right.version_comment))
        });
        let candidates = build_candidates(&action_pins);
        if candidates.len() <= 1 {
            continue;
        }
        let target = select_target(&candidates);
        let reason = target_reason(target, &candidates, action_pins.len());
        let summary = format_pin_list(&action_pins);
        let sha_count = candidates.len();
        for pin in &action_pins {
            if pin.sha == target.sha {
                continue;
            }
            findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: pin.file.clone(),
                line: pin.line,
                message: format!(
                    "`{action}` is pinned to {sha_count} different SHAs; standardize on `{}` ({reason}). Pins: {summary}",
                    target.sha,
                ),
                import: None,
                target: None,
            });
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

fn build_candidates(pins: &[ActionPin]) -> Vec<ShaCandidate<'_>> {
    let mut grouped: BTreeMap<&str, ShaCandidate<'_>> = BTreeMap::new();
    for pin in pins {
        let parsed = pin
            .version_comment
            .as_deref()
            .and_then(|comment| parse_version_comment(comment).map(|(tag, _)| (tag, comment)));
        grouped
            .entry(pin.sha.as_str())
            .and_modify(|candidate| {
                candidate.count += 1;
                if let Some((tag, label)) = &parsed {
                    let replace = match &candidate.best_version {
                        None => true,
                        Some((current, current_label)) => match tag.cmp(current) {
                            Ordering::Greater => true,
                            Ordering::Less => false,
                            Ordering::Equal => {
                                (label.len(), *label) > (current_label.len(), *current_label)
                            }
                        },
                    };
                    if replace {
                        candidate.best_version = Some((tag.clone(), *label));
                    }
                }
            })
            .or_insert_with(|| ShaCandidate {
                sha: pin.sha.as_str(),
                count: 1,
                best_version: parsed,
                first_file: pin.file.as_str(),
                first_line: pin.line,
            });
    }
    grouped.into_values().collect()
}

fn select_target<'a>(candidates: &'a [ShaCandidate<'a>]) -> &'a ShaCandidate<'a> {
    candidates
        .iter()
        .max_by(|left, right| compare_candidates(left, right))
        .expect("consistent action pins requires at least two candidates")
}

fn compare_candidates(left: &ShaCandidate<'_>, right: &ShaCandidate<'_>) -> Ordering {
    let left_ver = left.best_version.as_ref().map(|(tag, _)| tag);
    let right_ver = right.best_version.as_ref().map(|(tag, _)| tag);
    left_ver
        .cmp(&right_ver)
        .then(left.count.cmp(&right.count))
        .then(right.first_file.cmp(left.first_file))
        .then(right.first_line.cmp(&left.first_line))
        .then(right.sha.cmp(left.sha))
}

fn target_reason(
    target: &ShaCandidate<'_>,
    candidates: &[ShaCandidate<'_>],
    total_pins: usize,
) -> String {
    let target_ver = target.best_version.as_ref().map(|(tag, _)| tag);
    let tied_on_version: Vec<&ShaCandidate<'_>> = candidates
        .iter()
        .filter(|candidate| candidate.best_version.as_ref().map(|(tag, _)| tag) == target_ver)
        .collect();
    if let Some((_, label)) = &target.best_version {
        if tied_on_version.len() == 1 {
            return format!("highest version comment `{label}`");
        }
    }
    let tied_on_count = tied_on_version
        .iter()
        .filter(|candidate| candidate.count == target.count)
        .count();
    if tied_on_count == 1 {
        return format!("most frequent: {} of {total_pins} pins", target.count);
    }
    match &target.best_version {
        Some((_, label)) => format!(
            "tied on `{label}` and frequency; earliest pin at {}:{}",
            target.first_file, target.first_line
        ),
        None => format!(
            "tied on frequency; earliest pin at {}:{}",
            target.first_file, target.first_line
        ),
    }
}

fn format_pin_list(pins: &[ActionPin]) -> String {
    pins.iter()
        .map(|pin| match &pin.version_comment {
            Some(comment) => format!("{}:{} (`{}`, {comment})", pin.file, pin.line, pin.sha),
            None => format!("{}:{} (`{}`)", pin.file, pin.line, pin.sha),
        })
        .collect::<Vec<_>>()
        .join("; ")
}
