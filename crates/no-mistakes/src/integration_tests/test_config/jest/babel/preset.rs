//! The one read of a Jest preset, shared by transform recording and the
//! environment settings a preset can carry.
use super::super::materialize::MaterializeContext;
use super::{preset_path, Transforms};
use crate::integration_tests::runner_config::{read_request_source, with_program};
use std::path::{Path, PathBuf};

/// The one read of a project's preset, shared by the transform recording and
/// the environment settings that the preset can carry.
pub(crate) enum PresetReading {
    /// The preset file resolved but could not be read or parsed statically.
    Unreadable { path: PathBuf },
    /// No preset file resolved for the written name.
    Unresolved { name: String },
    Parsed {
        path: PathBuf,
        preset: Box<super::super::JestRawOptions>,
    },
}

pub(crate) fn read_preset(
    ctx: &MaterializeContext<'_>,
    root: &Path,
    transforms: &Transforms,
) -> Option<PresetReading> {
    let name = transforms.preset.as_ref()?;
    let name = super::super::mapper::expand_root_dir_in_value(name, root);
    let Some(path) = preset_path(ctx, root, &name) else {
        return Some(PresetReading::Unresolved { name });
    };
    Some(match parse_preset(ctx, &path, &name) {
        Some(preset) => PresetReading::Parsed {
            path,
            preset: Box::new(preset),
        },
        None => PresetReading::Unreadable { path },
    })
}

pub(super) fn preset_transforms(preset: &super::super::JestRawOptions) -> Transforms {
    let mut transforms = preset.transforms.clone();
    transforms.unknown |= preset.partly_read;
    transforms
}

fn parse_preset(
    ctx: &MaterializeContext<'_>,
    path: &Path,
    name: &str,
) -> Option<super::super::JestRawOptions> {
    let source = read_request_source(path).ok()?;
    if path.extension()? == "json" {
        return super::super::json::parse_json_options(path, &source).ok();
    }
    use crate::integration_tests::{project_config::ConfigProjectInput, types::Framework};
    let input = ConfigProjectInput {
        root: ctx.root,
        framework: Framework::Jest,
        raw: name,
        path,
        source: &source,
        config_dir: path.parent()?,
        resolver: ctx.resolver,
    };
    with_program(path, &source, |program, source| {
        // This read supplies transform and environment options only. A dynamic
        // matcher in the preset must not introduce a project-discovery fallback.
        crate::integration_tests::runner_config::without_jest_gaps(|| {
            super::super::ast::parse_program_options(program, source, path, &input)
        })
    })
    .ok()?
    .ok()
}
