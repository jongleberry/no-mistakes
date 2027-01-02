use crate::codebase::lang_frontends::{NativeHttpCallFact, NativeRouteFact};
use crate::codebase::ts_resolver::normalize_path;
use no_mistakes_invocation::RepoPath;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

#[derive(Debug, Clone, Default)]
pub struct SwiftPackageFacts {
    pub package_root: PathBuf,
    pub manifest_paths: Vec<PathBuf>,
    pub local_package_paths: Vec<String>,
    pub local_package_bindings: BTreeMap<String, String>,
    pub products: BTreeMap<String, Vec<String>>,
    /// Names in `products` that can hold more targets than the ones read.
    pub partial_products: BTreeSet<String>,
    /// The manifest can offer products that `products` does not hold, or not
    /// completely.
    pub has_unread_products: bool,
    /// Manifest lines that can add targets, dependencies or local packages that
    /// these facts do not hold.
    pub(crate) manifest_gaps: Vec<(PathBuf, super::manifest::ManifestGap)>,
    pub(crate) has_parse_error: bool,
    pub targets: BTreeMap<String, SwiftTargetFacts>,
    pub xcode: Option<super::xcode::SwiftXcodeOrigin>,
}

impl SwiftPackageFacts {
    /// Directories of the packages this one references by path.
    pub(super) fn local_package_roots(&self) -> Vec<PathBuf> {
        self.local_package_paths
            .iter()
            .map(|local| normalize_path(&RepoPath::resolve_os_path(&self.package_root, local)))
            .collect()
    }

    /// Unique path key for this package or Xcode project: the `.xcodeproj`
    /// path for Xcode projects (since sibling `.xcodeproj` bundles share a
    /// `package_root`) and `package_root` for SwiftPM packages.
    pub(crate) fn identity_path(&self) -> &std::path::Path {
        self.xcode
            .as_ref()
            .map(|origin| origin.project_path.as_path())
            .unwrap_or(self.package_root.as_path())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SwiftResourcePath {
    Declared(String),
    Resolved(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SwiftResource {
    pub path: SwiftResourcePath,
    pub copies_whole: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SwiftTargetFacts {
    pub name: String,
    pub is_test: bool,
    pub dependencies: Vec<String>,
    pub local_dependencies: BTreeSet<String>,
    pub product_packages: BTreeMap<String, String>,
    /// Packages that the target uses a product of, without a readable product
    /// name. Its files can import from them, but no product is linked.
    pub import_packages: BTreeSet<String>,
    pub guessed_root: bool,
    pub roots: Vec<PathBuf>,
    pub(crate) resources: Vec<SwiftResource>,
    pub sources: Option<Vec<PathBuf>>,
    pub exclude: Vec<PathBuf>,
    pub root_excludes: BTreeMap<PathBuf, Vec<PathBuf>>,
    pub members: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SwiftTestMethod {
    pub owner: String,
    pub name: String,
    pub params: Option<String>,
    pub is_swift_testing: bool,
}

impl SwiftTestMethod {
    pub(crate) fn xcodebuild_arg(&self) -> String {
        if self.is_swift_testing {
            format!("{}({})", self.name, self.params.as_deref().unwrap_or(""))
        } else {
            self.name.clone()
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum XCTestClass {
    Base(String),
    Final(String),
}

#[derive(Debug, Clone)]
pub(crate) struct SwiftPropertyOwner {
    pub owner: String,
    pub name: String,
    pub vis: super::exports::SwiftVis,
    pub is_static: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SwiftFileFacts {
    pub(crate) xctest_class: Option<XCTestClass>,
    pub has_parse_error: bool,
    pub path: PathBuf,
    pub target: Option<String>,
    pub is_support: bool,
    pub possible_bases: BTreeSet<String>,
    pub test_classes: BTreeSet<String>,
    pub(crate) test_methods: BTreeSet<SwiftTestMethod>,
    pub has_nested_test_suites: bool,
    pub filter_blocker: Option<&'static str>,
    pub result_names: Vec<String>,
    pub aliases: Vec<String>,
    pub imports: Vec<String>,
    pub declarations: Vec<String>,
    pub declaration_lines: Vec<u32>,
    pub declaration_kinds: Vec<&'static str>,
    pub references: Vec<String>,
    pub(crate) property_owners: Vec<SwiftPropertyOwner>,
    pub(crate) extension_reads: Vec<(String, Vec<(String, bool)>)>,
    pub helper_calls: Vec<String>,
    pub endpoint_paths: Vec<String>,
    #[doc(hidden)]
    pub routes: Vec<NativeRouteFact>,
    pub http_call_facts: Vec<NativeHttpCallFact>,
    pub(crate) file_reads: super::source::file_reads::SwiftFileReadFacts,
    pub(crate) invocations: super::source::invocations::SwiftFileInvocations,
    pub exports: super::exports::SwiftExportFacts,
}

#[derive(Debug, Clone, Default)]
pub struct SwiftFactMap {
    pub packages: Vec<SwiftPackageFacts>,
    pub files: BTreeMap<PathBuf, SwiftFileFacts>,
    pub declarations: HashMap<String, BTreeSet<PathBuf>>,
    pub files_by_target: HashMap<String, BTreeSet<PathBuf>>,
    /// Maps `(file_path, target_name)` to indices in `packages` for Xcode targets
    /// whose `members` contain `file_path`. Built once per request.
    pub xcode_target_owners: HashMap<(PathBuf, String), Vec<usize>>,
    pub unread_files: BTreeSet<PathBuf>,
    /// Explicit tests.swift.packages entries without a usable manifest.
    pub missing_package_roots: BTreeSet<PathBuf>,
    pub invocations_collected: bool,
    pub xcode_diagnostics: Vec<super::xcode::SwiftXcodeDiagnostic>,
}
