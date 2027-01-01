use super::reconstruction::apply_unified_hunks;
use crate::diff_parser::DiffFile;
use anyhow::{bail, Result};

pub(crate) fn checkout_endpoints(checkout: &str, patch: &DiffFile) -> Result<(String, String)> {
    // An empty hunk range can apply to both sides of a patch. Require
    // an unambiguous checkout side before using its keys to skip tests.
    match (
        apply_unified_hunks(checkout, patch, true),
        apply_unified_hunks(checkout, patch, false),
    ) {
        (Ok(before), Ok(after)) if before == checkout && after == checkout => Ok((before, after)),
        (Ok(_), Ok(_)) => {
            bail!("unified diff applies in both directions with ambiguous changed keys")
        }
        (Ok(before), Err(_)) => Ok((before, checkout.to_string())),
        (Err(_), Ok(after)) => Ok((checkout.to_string(), after)),
        (Err(reverse), Err(forward)) => bail!(
            "unified diff applies to neither checkout side (reverse: {reverse}; forward: {forward})"
        ),
    }
}
