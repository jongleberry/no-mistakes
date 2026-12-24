//! Follows what macros and computed paths take to the files they name. A path in
//! the body of a macro starts at each file with a call.
use super::super::super::syntax::unexpanded::{Call, Target, Written, WrittenPath};
use super::super::super::OrdinaryWorkspace;
use super::super::ExternalPaths;
use super::{ends_with, module_files, UnreadInclude};
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{fx_map, FxHashMap, FxHashSet, PathSet};
use std::path::{Path, PathBuf};

mod names;

pub(super) struct Expansions<'a> {
    workspace: &'a OrdinaryWorkspace,
    inventory: &'a PathSet,
    written: Vec<(&'a Path, &'a Written)>,
    calls: FxHashMap<&'a str, Vec<(&'a Path, &'a Call)>>,
    defined: FxHashSet<&'a str>,
    pub(super) taken: FxHashMap<&'a Path, Vec<(PathBuf, bool)>>,
    pub(super) unread: Vec<UnreadInclude>,
}

/// A file where something is expanded, with what the call passes.
#[derive(Clone)]
struct Site<'a> {
    file: &'a Path,
    arguments: Vec<&'a str>,
    /// Whether each argument is the whole of what a macro parameter holds.
    plain: bool,
}

impl<'a> Expansions<'a> {
    pub(super) fn new(
        workspace: &'a OrdinaryWorkspace,
        inventory: &'a PathSet,
        files: impl Iterator<Item = &'a (PathBuf, ExternalPaths)>,
    ) -> Self {
        let mut found = Self {
            workspace,
            inventory,
            written: Vec::new(),
            calls: fx_map(),
            defined: FxHashSet::default(),
            taken: fx_map(),
            unread: Vec::new(),
        };
        for (file, links) in files {
            if let Some(text) = links.text() {
                found.text(file, text);
            }
            let Some(tokens) = links.unexpanded() else {
                continue;
            };
            let written = tokens.written.iter();
            found
                .written
                .extend(written.map(|one| (file.as_path(), one)));
            let defined = tokens.defined.iter();
            found.defined.extend(defined.map(String::as_str));
            for call in &tokens.calls {
                let calls = found.calls.entry(call.name.as_str()).or_default();
                calls.push((file.as_path(), call));
            }
        }
        found
    }

    pub(super) fn resolve(&mut self) {
        for (file, written) in std::mem::take(&mut self.written) {
            let sites = match &written.within {
                None => vec![Site::new(file, None)],
                Some(name) => self.sites(name, &mut Vec::new()),
            };
            for site in sites {
                match &written.target {
                    Target::Module(module) => {
                        for directory_owned in [false, true] {
                            let files =
                                module_files(site.file, module, self.inventory, directory_owned);
                            self.taken.entry(site.file).or_default().extend(files);
                        }
                    }
                    Target::File(_) => self.take(file, written, site),
                }
            }
        }
        self.unknown_macros();
    }

    /// Where the body of `name` ends up. A call in the body of another macro is
    /// expanded where that one is called.
    fn sites(&self, name: &'a str, around: &mut Vec<&'a str>) -> Vec<Site<'a>> {
        if around.contains(&name) {
            return Vec::new();
        }
        around.push(name);
        let mut sites = Vec::new();
        for &(file, call) in self.calls.get(name).into_iter().flatten() {
            let Some(outer) = &call.within else {
                sites.push(Site::new(file, Some(call)));
                continue;
            };
            for mut site in self.sites(outer, around) {
                let inner = Site::new(file, Some(call));
                if call.forwards {
                    // `$name` alone hands on the argument as it is.
                    site.plain &= inner.arguments.len() == 1;
                    site.arguments.extend(inner.arguments);
                } else {
                    (site.arguments, site.plain) = (inner.arguments, inner.plain);
                }
                sites.push(site);
            }
        }
        around.pop();
        sites
    }

    fn take(&mut self, file: &'a Path, written: &Written, site: Site<'a>) {
        let Target::File(path) = &written.target else {
            return;
        };
        let base = if path.manifest_relative {
            self.workspace.package_dir(site.file)
        } else {
            site.file.parent()
        };
        let filled = path.fill("").filter(|_| !written.quoted);
        let (Some(base), Some(_)) = (base, filled) else {
            return self.unreadable(file, written, &site, path);
        };
        let named = |argument: &str| {
            let at = normalize_path(&base.join(path.fill(argument)?));
            self.inventory.get(&at).cloned()
        };
        let found: Vec<_> = match path.arguments() {
            0 => named("").into_iter().collect(),
            _ => site.arguments.iter().filter_map(|one| named(one)).collect(),
        };
        // One plain argument is the whole of the part that is missing, so a file
        // that is not there is not in the repository.
        let known = match path.arguments() {
            0 => true,
            1 => site.plain && !site.arguments.is_empty(),
            _ => false,
        };
        if found.is_empty() && !known {
            self.unreadable(file, written, &site, path);
        }
        let found = found.into_iter().map(|file| (file, true));
        self.taken.entry(site.file).or_default().extend(found);
    }

    /// A path that cannot be read, or code that ends up in a package that is not
    /// known. It only counts when a file of another package can be meant.
    fn unreadable(&mut self, file: &Path, written: &Written, site: &Site<'_>, path: &WrittenPath) {
        let ending = path.ending();
        if let Some(ending) = &ending {
            let package = self.workspace.package_dir(site.file);
            let mut files = self.inventory.iter().filter(|at| ends_with(at, ending));
            if !files.any(|at| self.workspace.package_dir(at) != package) {
                return;
            }
        }
        self.unread(file, site.file, Some(written.line), ending);
        if let Some(include) = self.unread.last_mut() {
            include.elsewhere = written.quoted;
        }
    }

    fn unread(&mut self, file: &Path, site: &Path, line: Option<usize>, ends_with: Option<String>) {
        let package = self.workspace.package_dir(site).map(Path::to_path_buf);
        self.unread.push(UnreadInclude {
            file: file.to_path_buf(),
            line,
            package,
            package_name: None,
            elsewhere: false,
            hides_links: false,
            ends_with,
            failure: None,
        });
    }
}

impl<'a> Site<'a> {
    fn new(file: &'a Path, call: Option<&'a Call>) -> Self {
        let arguments = call.into_iter().flat_map(|call| &call.arguments);
        Self {
            file,
            arguments: arguments.map(String::as_str).collect(),
            plain: call.is_some_and(|call| call.plain),
        }
    }
}
