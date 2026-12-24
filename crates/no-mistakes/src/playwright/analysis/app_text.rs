use crate::playwright::config::Settings;
use crate::playwright::fsutil::{build_config_globset, VisiblePathSnapshot};
use anyhow::{Context, Result};
pub use no_mistakes_playwright::analysis::app_text::*;
use rayon::prelude::*;
use std::path::Path;

pub(crate) fn collect_app_text_targets_from_visible(
    root: &Path,
    settings: &Settings,
    snapshot: &VisiblePathSnapshot,
) -> Result<Vec<AppTextTarget>> {
    let include = build_config_globset(&settings.selector_include)?;
    let exclude = build_config_globset(&settings.selector_exclude)?;
    let include_all = settings.selector_include.is_empty();
    let source_files =
        crate::playwright::analysis::app_collect::collect_selector_source_files_from_visible(
            root,
            settings,
            &include,
            &exclude,
            include_all,
            snapshot,
        );
    let options = AppTextOptions {
        selector_attributes: &settings.selector_attributes,
        component_selector_attributes: &settings.component_selector_attributes,
        html_ids: settings.html_ids,
    };

    let mut targets = source_files
        .par_iter()
        .try_fold(Vec::new, |mut targets, path| -> Result<_> {
            crate::ast::with_request_parse_cache(|| {
                let source = crate::playwright::fsutil::read_snapshot_source(snapshot, root, path)
                    .context(format!("reading selector source {}", path.display()))?;
                targets.extend(extract_app_text_targets(root, path, &source, &options)?);
                Ok(targets)
            })
        })
        .try_reduce(Vec::new, |mut left, mut right| -> Result<_> {
            left.append(&mut right);
            Ok(left)
        })?;
    targets.sort();
    targets.dedup();
    Ok(targets)
}
