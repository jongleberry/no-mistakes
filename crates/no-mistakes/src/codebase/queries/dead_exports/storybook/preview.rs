use super::super::super::diagnostics::Reason;
use super::super::super::shared::Target;
use super::super::next;
use super::{Role, StorybookContext};
use crate::codebase::ts_symbols::Export;
use std::path::PathBuf;

const PREVIEW_EXTENSIONS: &[&str] = &[
    "js", "ts", "jsx", "tsx", "mjs", "mts", "mtsx", "cjs", "cts", "ctsx",
];
const PREVIEW_NAMED_EXPORTS: &[&str] = &[
    "parameters",
    "decorators",
    "loaders",
    "argTypes",
    "argTypesEnhancers",
    "args",
    "argsEnhancers",
    "globals",
    "globalTypes",
    "initialGlobals",
    "tags",
    "beforeAll",
    "beforeEach",
    "afterEach",
    "render",
    "renderToCanvas",
    "applyDecorators",
    "runStep",
    "mount",
    "testingLibraryRender",
];

pub(super) fn is_preview_export(export: &Export) -> bool {
    next::is_default_value(export) || PREVIEW_NAMED_EXPORTS.contains(&export.name.as_str())
}

pub(super) fn classify<'a>(target: &Target, configs: &[PathBuf]) -> Option<StorybookContext<'a>> {
    let mut matched_existing = false;
    let mut missing_gaps = Vec::new();
    for cfg in configs {
        let Some(dir) = cfg.parent() else { continue };
        let active_preview = PREVIEW_EXTENSIONS
            .iter()
            .map(|ext| dir.join(format!("preview.{ext}")))
            .find(|path| target.visible_files().contains(path));
        if active_preview.as_ref() != Some(&target.abs_file) {
            continue;
        }
        if target.visible_files().contains(cfg) {
            matched_existing = true;
            break;
        }
        match target.sources.read_source_path(cfg) {
            Ok(_) => {
                matched_existing = true;
                break;
            }
            Err(err) => missing_gaps.push((
                cfg.clone(),
                Reason::OperationalError,
                format!("configured Storybook config could not be read: {err}"),
            )),
        }
    }
    if matched_existing {
        return Some(StorybookContext {
            role: Role::Preview { uncertain: false },
            gaps: Vec::new(),
        });
    }
    (!missing_gaps.is_empty()).then_some(StorybookContext {
        role: Role::Preview { uncertain: true },
        gaps: missing_gaps,
    })
}
