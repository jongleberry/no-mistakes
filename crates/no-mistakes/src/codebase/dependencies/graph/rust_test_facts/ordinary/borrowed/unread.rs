//! An include whose file cannot be told.
use std::collections::BTreeSet;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

/// Code that compiles another file, where the file cannot be told.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[doc(hidden)]
pub struct UnreadInclude {
    pub(crate) file: PathBuf,
    /// The file that ends up with it: the one with the call when `file` has it in
    /// the body of a macro.
    pub(crate) site: PathBuf,
    pub(crate) line: Option<usize>,
    /// The folder of the package that compiles it.
    pub(crate) package: Option<PathBuf>,
    /// The name that the facts use for that package.
    pub(crate) package_name: Option<String>,
    /// `quote!` writes it, so another package can be the one that compiles it.
    pub(crate) elsewhere: bool,
    /// A name link between listed files can be missing because of it.
    pub(crate) hides_links: bool,
    /// What the path of the file ends in, when that much can be read.
    pub(crate) ends_with: Option<String>,
    /// Why `file` itself cannot be read.
    pub(crate) failure: Option<ErrorKind>,
    /// What `file` imports from the package that compiles it, where the code of
    /// that package does not show the declaration. Empty for an include.
    pub(crate) names: BTreeSet<String>,
    /// The modules and includes of the files that it can take.
    pub(crate) below: BTreeSet<PathBuf>,
}

impl UnreadInclude {
    /// A file that cannot be read can take any other one.
    pub(crate) fn whole_file(file: &Path, package: &Path, error: &Error) -> Self {
        Self {
            file: file.to_path_buf(),
            site: file.to_path_buf(),
            line: None,
            package: Some(package.to_path_buf()),
            package_name: None,
            elsewhere: false,
            hides_links: false,
            ends_with: None,
            failure: Some(error.kind()),
            names: BTreeSet::new(),
            below: BTreeSet::new(),
        }
    }

    /// `package` compiles `file`, and `names` cannot be followed there.
    pub(crate) fn lost_names(
        file: PathBuf,
        (package, package_name): (PathBuf, String),
        names: BTreeSet<String>,
    ) -> Self {
        Self {
            site: file.clone(),
            file,
            line: None,
            package: Some(package),
            package_name: Some(package_name),
            elsewhere: false,
            hides_links: true,
            ends_with: None,
            failure: None,
            names,
            below: BTreeSet::new(),
        }
    }

    pub(crate) fn message(&self) -> String {
        if let Some(failure) = self.failure {
            return format!("the file cannot be read ({failure})");
        }
        if let Some(package) = self
            .package_name
            .as_ref()
            .filter(|_| !self.names.is_empty())
        {
            let names: Vec<_> = self.names.iter().map(|name| format!("`{name}`")).collect();
            return format!(
                "package `{package}` compiles this file, and its code does not show where it declares {}",
                names.join(", ")
            );
        }
        match (self.line, &self.ends_with) {
            (Some(line), Some(ending)) => format!(
                "line {line}: may compile a file of another package whose path ends in `{ending}`"
            ),
            (Some(line), None) => {
                format!("line {line}: the path of an included file cannot be read")
            }
            (None, name) => {
                let name = name.as_deref().unwrap_or_default();
                let name = name.trim_start_matches('/');
                format!("the file is not valid Rust, and it names `{name}`")
            }
        }
    }

    /// Whether the dependencies of `file` can be incomplete because of it.
    pub(crate) fn concerns(&self, file: &Path) -> bool {
        file == self.file || file == self.site || self.can_take(file)
    }

    /// Whether `file` can be the one that is meant, or come with it.
    pub(crate) fn can_take(&self, file: &Path) -> bool {
        if !self.names.is_empty() {
            return file == self.file;
        }
        match &self.ends_with {
            Some(ending) => ends_with(file, ending) || self.below.contains(file),
            None => file.extension().is_some_and(|extension| extension == "rs"),
        }
    }
}

pub(super) fn ends_with(file: &Path, ending: &str) -> bool {
    no_mistakes_invocation::RepoPath::slash_os_display(file).ends_with(ending)
}
