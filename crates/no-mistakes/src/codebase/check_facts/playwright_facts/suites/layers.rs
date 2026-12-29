use no_mistakes_playwright::playwright_urls::computed::SuiteOptions;
use std::path::{Path, PathBuf};

use super::resolve::{resolve_object, writes::Scope};
use super::{CheckFileFacts, FileIdMap};

#[derive(Clone, PartialEq, Eq, Hash)]
pub(in super::super) struct LayerId {
    path: PathBuf,
    start: u32,
}

impl LayerId {
    pub(super) fn new(path: &Path, start: u32) -> Self {
        Self {
            path: path.to_path_buf(),
            start,
        }
    }
}

#[derive(Clone, PartialEq)]
pub(in super::super) struct ObjectBinding {
    pub(super) may_replace_page: bool,
    pub(super) options: SuiteOptions,
    pub(super) id: Option<LayerId>,
}

#[derive(Clone, PartialEq)]
pub(super) enum LayerKey {
    Direct(LayerId),
    Local(String),
    Unknown,
}

#[derive(Clone, PartialEq)]
pub(in super::super) struct LayerDefinition {
    pub(super) key: LayerKey,
    pub(super) options: SuiteOptions,
}

#[derive(Clone, PartialEq)]
pub(super) struct ResolvedLayer {
    may_replace_page: bool,
    pub(super) id: Option<LayerId>,
    pub(super) options: SuiteOptions,
}

#[derive(Clone, PartialEq)]
pub(super) struct TestResolution {
    pub(super) layers: Vec<ResolvedLayer>,
    pub(super) effective: SuiteOptions,
}

impl TestResolution {
    pub(super) fn empty() -> Self {
        Self::forward(Vec::new())
    }

    pub(super) fn forward(layers: Vec<ResolvedLayer>) -> Self {
        let mut effective = SuiteOptions::Inherit;
        for layer in &layers {
            effective = inherit(layer.options.clone(), effective);
        }
        // A later base settles the URL, but cannot restore the project page.
        // Keep that URL for planning without claiming coverage.
        if let SuiteOptions::Base(base) = &effective {
            if layers.iter().any(|layer| layer.may_replace_page) {
                effective = SuiteOptions::Unreadable(vec![base.clone()]);
            }
        }
        Self { layers, effective }
    }

    pub(super) fn outward(layers: Vec<ResolvedLayer>) -> Self {
        Self::forward(layers.into_iter().rev().collect())
    }
}

pub(super) fn definitions(
    files: &FileIdMap<CheckFileFacts>,
    resolver: &Scope<'_>,
    path: &Path,
    definitions: &[LayerDefinition],
    budget: &mut usize,
) -> Vec<ResolvedLayer> {
    definitions
        .iter()
        .map(|definition| {
            let object = match &definition.key {
                LayerKey::Local(name) => resolve_object(files, resolver, path, name, budget),
                _ => None,
            };
            if let Some(object) = object {
                return ResolvedLayer {
                    may_replace_page: object.may_replace_page,
                    id: object.id,
                    options: fixture_options(object.options),
                };
            }
            ResolvedLayer {
                may_replace_page: false,
                id: match &definition.key {
                    LayerKey::Direct(id) => Some(id.clone()),
                    _ => None,
                },
                options: definition.options.clone(),
            }
        })
        .collect()
}

fn fixture_options(options: SuiteOptions) -> SuiteOptions {
    match options {
        SuiteOptions::InitialBase(base) => SuiteOptions::Base(base),
        other => other,
    }
}

pub(super) fn append_merged(layers: &mut Vec<ResolvedLayer>, chain: &[ResolvedLayer]) {
    let mut existing = crate::fx::fx_set();
    for layer in layers.iter() {
        if let Some(id) = &layer.id {
            existing.insert(id.clone());
        }
    }
    for layer in chain {
        if layer.id.as_ref().is_some_and(|id| existing.contains(id)) {
            continue;
        }
        layers.push(layer.clone());
    }
}

// Apply layers from the root to the newest.
// Keep candidate bases while the URL is uncertain. A later literal settles
// the URL, but an actual page replacement still prevents route credit.
fn inherit(newer: SuiteOptions, older: SuiteOptions) -> SuiteOptions {
    use SuiteOptions::{Base, Inherit, Replace, UnknownBase, Unreadable};
    match (newer, older) {
        (Inherit, layer) | (layer, Inherit) => layer,
        (base @ Base(_), Base(_) | UnknownBase | Unreadable(_)) => base,
        (UnknownBase, Base(_) | UnknownBase) => UnknownBase,
        (Unreadable(mut bases), Base(older)) => {
            bases.push(older);
            Unreadable(bases)
        }
        (Unreadable(newer), Unreadable(mut older)) => {
            older.extend(newer);
            Unreadable(older)
        }
        (layer @ Unreadable(_), UnknownBase) | (UnknownBase, layer @ Unreadable(_)) => layer,
        _ => Replace,
    }
}
