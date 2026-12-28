//! Filling a helper call's hole from its summary.

use super::super::split::with_origin_entry;
use super::{HelperSummary, ImportedSite, SiteArg};
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use std::path::Path;

impl HelperSummary {
    /// The text that fills a call's hole.
    ///
    /// Helper text is attributed to `helper`. A string literal spliced into a
    /// template is attributed to `caller` instead, at the literal's own line.
    pub fn fill(&self, site: &ImportedSite, helper: &Path, caller: &Path) -> Option<RecoveredSql> {
        let builders = site
            .args
            .iter()
            .filter(|arg| **arg == SiteArg::Builder)
            .count();
        let recovered = match self {
            Self::Static(sql) if builders == 0 => sql.clone(),
            Self::Template(template) if builders == 0 => {
                let literals = site
                    .args
                    .iter()
                    .map(|arg| match arg {
                        SiteArg::Literal(literal) => Some(literal.splice(caller)),
                        _ => None,
                    })
                    .collect::<Option<Vec<_>>>()?;
                template.apply(&literals)?
            }
            Self::Builder(builder)
                if builders == 1
                    && site.args.len() == builder.parameter_count
                    && site.args.get(builder.parameter_index) == Some(&SiteArg::Builder) =>
            {
                builder.suffix.clone()
            }
            _ => return None,
        };
        Some(with_origin_entry(recovered).with_source_file(helper))
    }
}
