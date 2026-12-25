use super::{
    finding,
    findings::{FileOutcome, SiteIdentity},
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::cmp::Ordering;

/// Keeps one finding for each lock: of two readings of one lock, the one
/// `FileOutcome::settle` keeps. Locks of one reading that share an identity
/// stay apart by their category. With `per_line`, so do callers that reach one
/// lock from different lines.
pub fn keep_one_per_lock(sites: &mut Vec<(SiteIdentity, RuleFinding)>, per_line: bool) {
    let line = |finding: &RuleFinding, other: &RuleFinding| {
        if per_line {
            (&finding.file, finding.line).cmp(&(&other.file, other.line))
        } else {
            Ordering::Equal
        }
    };
    // Neighbours come first, so a reading with one lock joins one of them.
    sites.sort_by(|(site, finding), (other, earlier)| {
        let neighbours = (other.has_neighbour(), site.has_neighbour());
        site.cmp(other)
            .then_with(|| line(finding, earlier))
            .then(neighbours.0.cmp(&neighbours.1))
            .then_with(|| match neighbours {
                (true, true) => finding.target.cmp(&earlier.target),
                _ => Ordering::Equal,
            })
            .then(site.is_placed().cmp(&other.is_placed()))
    });
    sites.dedup_by(|(site, finding), (previous, earlier)| {
        let both_neighbours = site.has_neighbour() && previous.has_neighbour();
        site == previous
            && line(finding, earlier).is_eq()
            && !(both_neighbours && finding.target != earlier.target)
    });
}

pub fn evaluate(
    application: &str,
    config_file: String,
    ceiling: usize,
    out: &mut FileOutcome,
    sites: Vec<(SiteIdentity, RuleFinding)>,
) -> Option<RuleFinding> {
    let count = sites.len();
    let message = match count.cmp(&ceiling) {
        Ordering::Equal => return None,
        Ordering::Less => format!(
            "{application} found {count} unmarked PostgreSQL lock sites below options.maxUnmarked ({ceiling}). Lower options.maxUnmarked to {count}."
        ),
        Ordering::Greater => {
            for (site, finding) in sites {
                out.report(site, finding);
            }
            let message = format!(
                "{application} found {count} unmarked PostgreSQL lock sites exceeding options.maxUnmarked ({ceiling}). Add reasons to the unmarked locks."
            );
            out.findings.push(finding(config_file, 1, message, "max-unmarked".into()));
            return None;
        }
    };
    Some(finding(config_file, 1, message, "max-unmarked".into()))
}
