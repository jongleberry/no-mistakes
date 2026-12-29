//! Recovering executor SQL that is built by helper functions, including
//! helpers imported from other modules.
//!
//! Layering mirrors `relative`: the single-file walk records what it can prove
//! about the file itself (summaries of its own helpers, and the imported-helper
//! calls it composes SQL from) and the prepared resolver finishes the job later.
//! No module here reads a file, parses, or resolves an import.

mod argument_key;
mod const_record;
mod constant;
pub(in crate::embedded) mod dag;
pub mod finalize;
mod fragment_arg;
mod given;
pub mod inserted;
pub mod program;
pub mod returns;
pub mod sentinel;
mod sites;
pub mod splice;
pub mod split;
pub mod summary;
pub mod template;
pub(super) mod unpublish;

pub use const_record::{ConstRecordValue, ExportedConstRecord, ImportedRecordEscape};
pub use constant::ExportedConstant;
pub use fragment_arg::FragmentArg;
pub use given::{GivenCall, GivenStep};
pub use sites::Sites;
pub use summary::{
    BuilderHelper, HelperSummary, ImportedSite, LiteralArg, PendingImportedSql, SiteArg, SiteKind,
};

/// A lookup result can bind only after checking the caller's inputs and
/// any function to which the lookup delegates its return.
#[derive(Clone, PartialEq, Eq)]
pub enum ReturnKind {
    /// Every explicit return is a primitive, regardless of the arguments.
    Primitive,
    /// A const initialized by an imported function that must return a primitive.
    Generated(String),
    /// Selected fields of a fresh record. None denotes confirmed query data.
    Fields(crate::fx::FxHashMap<String, Option<String>>),
    Scalar,
    Lookup {
        delegate: Option<String>,
        inputs: Vec<String>,
    },
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LookupCall {
    pub name: String,
    pub member: Option<String>,
    pub field: Option<String>,
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
