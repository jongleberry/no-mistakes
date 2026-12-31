//! Angular CLI (`angular.json`) and Nx (`project.json`) workspaces, read once
//! from the request's file inventory and source store. `dead-exports`, graph
//! `fileReplacements` edges and test planning all derive from this model.

mod effective;
mod load;
mod model;
mod parse;
mod replacements;

pub(crate) use effective::BuildChoice;
pub(crate) use load::load;
pub(crate) use model::{AngularProject, AngularWorkspace, BuilderKind, TargetKind, UnreadableKind};
#[cfg(test)]
pub(crate) use parse::parse_jsonc;
#[cfg(test)]
pub(crate) use replacements::Layer;
pub(crate) use replacements::{BuildVariant, VariantReplacements};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
