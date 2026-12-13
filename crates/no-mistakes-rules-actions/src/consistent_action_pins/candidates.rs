use super::parse::{parse_version_comment, VersionTag};
use super::ActionPin;
use std::cmp::Ordering;
use std::collections::BTreeMap;

pub(super) struct ShaCandidate<'a> {
    pub(super) sha: &'a str,
    pub(super) count: usize,
    pub(super) best_version: Option<(VersionTag, &'a str)>,
    pub(super) first_file: &'a str,
    pub(super) first_line: usize,
}

pub(super) fn build_candidates(pins: &[ActionPin]) -> Vec<ShaCandidate<'_>> {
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
                        Some((cur, cur_label)) => match tag.cmp(cur) {
                            Ordering::Greater => true,
                            Ordering::Less => false,
                            Ordering::Equal => {
                                (label.len(), *label) > (cur_label.len(), *cur_label)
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

pub(super) fn select_target<'a>(candidates: &'a [ShaCandidate<'a>]) -> &'a ShaCandidate<'a> {
    candidates
        .iter()
        .max_by(|left, right| compare_candidates(left, right))
        .expect("consistent action pins requires at least one candidate")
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

pub(super) fn target_reason(
    target: &ShaCandidate<'_>,
    candidates: &[ShaCandidate<'_>],
    total_pins: usize,
) -> String {
    let target_ver = target.best_version.as_ref().map(|(tag, _)| tag);
    let tied: Vec<&ShaCandidate<'_>> = candidates
        .iter()
        .filter(|c| c.best_version.as_ref().map(|(tag, _)| tag) == target_ver)
        .collect();
    if let Some((_, label)) = &target.best_version {
        if tied.len() == 1 {
            return format!("highest version comment `{label}`");
        }
    }
    if tied.iter().filter(|c| c.count == target.count).count() == 1 {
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

pub(super) fn format_pin_list(pins: &[ActionPin]) -> String {
    pins.iter()
        .map(|pin| match &pin.version_comment {
            Some(comment) => format!("{}:{} (`{}`, {comment})", pin.file, pin.line, pin.sha),
            None => format!("{}:{} (`{}`)", pin.file, pin.line, pin.sha),
        })
        .collect::<Vec<_>>()
        .join("; ")
}
