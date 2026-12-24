use super::{finding, findings::FileOutcome};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::cmp::Ordering;
pub fn evaluate(
    application: &str,
    config_file: String,
    ceiling: usize,
    out: &mut FileOutcome,
    sites: Vec<(super::findings::SiteIdentity, RuleFinding)>,
) -> Option<RuleFinding> {
    let count = sites.len();
    let message = match count.cmp(&ceiling) {
        Ordering::Equal => return None,
        Ordering::Less => format!(
            "{application} found {count} unmarked PostgreSQL lock sites below options.maxUnmarked ({ceiling}). Lower options.maxUnmarked to {count}."
        ),
        Ordering::Greater => {
            for (site, finding) in sites {
                out.report(&site, finding);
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
