use super::model::{AngularTarget, AngularWorkspace, TargetKind};
use crate::codebase::ts_resolver::normalize_path;
use serde_json::Value;
use std::path::PathBuf;

/// The option layer that declares a `fileReplacements` array.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Layer {
    /// The target's base `options`.
    Options,
    Configuration(String),
}

/// One declared array of replacements: a build target and the layer holding it.
/// A later array replaces an earlier one, so a build uses exactly one variant.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct BuildVariant {
    pub(crate) project: String,
    pub(crate) target: String,
    pub(crate) layer: Layer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Replacement {
    /// The `replace` value as declared in the manifest.
    pub(crate) declared: String,
    pub(crate) replace: PathBuf,
    pub(crate) with: PathBuf,
}

#[derive(Clone, Debug)]
pub(crate) struct VariantReplacements {
    pub(crate) variant: BuildVariant,
    pub(crate) entries: Vec<Replacement>,
}

pub(super) fn layer_value<'a>(target: &'a AngularTarget, layer: &Layer) -> Option<&'a Value> {
    match layer {
        Layer::Options => target.options.as_ref(),
        Layer::Configuration(name) => target.configuration(name),
    }
}

pub(super) fn declared_array<'a>(
    target: &'a AngularTarget,
    layer: &Layer,
) -> Option<&'a Vec<Value>> {
    layer_value(target, layer)?
        .get("fileReplacements")?
        .as_array()
}

impl AngularWorkspace {
    /// Every declared `fileReplacements` array of every build target, with the
    /// target identity and layer kept, in manifest order.
    pub(crate) fn replacement_sets(&self) -> Vec<VariantReplacements> {
        let mut sets = Vec::new();
        for project in &self.projects {
            for target in &project.targets {
                if !matches!(target.kind, TargetKind::Build(_)) {
                    continue;
                }
                let layers = std::iter::once(Layer::Options).chain(
                    target
                        .configurations
                        .iter()
                        .map(|(name, _)| Layer::Configuration(name.clone())),
                );
                for layer in layers {
                    let Some(array) = declared_array(target, &layer) else {
                        continue;
                    };
                    let entries = array
                        .iter()
                        .filter_map(|entry| {
                            let declared = entry.get("replace")?.as_str()?;
                            let with = entry.get("with")?.as_str()?;
                            Some(Replacement {
                                declared: declared.to_string(),
                                replace: normalize_path(&project.base_dir.join(declared)),
                                with: normalize_path(&project.base_dir.join(with)),
                            })
                        })
                        .collect();
                    sets.push(VariantReplacements {
                        variant: BuildVariant {
                            project: project.name.clone(),
                            target: target.name.clone(),
                            layer,
                        },
                        entries,
                    });
                }
            }
        }
        sets
    }
}
