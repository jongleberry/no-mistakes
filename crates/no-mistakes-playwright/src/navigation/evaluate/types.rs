use super::instances::InstanceId;
use super::values::{FileId, Site, TextId, Value};
use crate::navigation::ir::FileNavigation;
use no_mistakes_ts_facts::fx::FxHashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Pre-extracted export names and star re-exports for an inert module.
#[derive(Clone, Debug)]
pub struct StaticModuleExports {
    pub names: Vec<String>,
    pub star_exports: Vec<String>,
    pub is_inert: bool,
}

/// The files a spec can import. The caller owns parsing and resolution.
pub trait NavigationModules: Sync {
    /// The project file an import names, or `None` for an external package.
    fn resolve(&self, specifier: &str, importer: &Path) -> Option<PathBuf>;
    fn facts(&self, path: &Path) -> Option<Arc<FileNavigation>>;
    /// Whether `path` has no facts because it does not parse.
    fn is_unparsed(&self, path: &Path) -> bool;
    /// Optional zero-parse export summary for a module already known to be inert.
    fn static_exports(&self, _path: &Path) -> Option<StaticModuleExports> {
        None
    }
}

#[derive(Clone)]
pub(super) struct File {
    pub(super) path: PathBuf,
    pub(super) facts: Arc<FileNavigation>,
    /// The file this is a copy of, or the file itself.
    pub(super) origin: FileId,
    /// The instance this copy runs for.
    pub(super) owner: Option<InstanceId>,
    pub(super) imports: FxHashMap<TextId, Option<FileId>>,
    /// The evaluator's id of each text of the file, once it is needed.
    pub(super) texts: Vec<TextId>,
    /// Where the result of each expression is, once it is computed.
    pub(super) results: Vec<u32>,
    /// Cached star-export routing index for this file when using shared modules.
    pub(super) star_index: Option<Option<Arc<super::shared_exports::StarExportIndex>>>,
}

/// A fixture as the tests of `root` see it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct FixtureKey {
    pub(super) root: Option<Site>,
    /// The test object whose definitions apply first.
    pub(super) level: Option<Site>,
    pub(super) name: TextId,
    /// Skip the definition of `level`, because that one is asking.
    pub(super) overridden: bool,
}

/// A result that is computed at most once in a round.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Memo {
    Expression(Site),
    Variable(Site),
    Export(FileId, TextId),
    Property(Site, TextId),
    Members(Value),
    Items(Site),
    /// A fixture of the first test object, looked up from the second one.
    Fixture(FixtureKey),
}
