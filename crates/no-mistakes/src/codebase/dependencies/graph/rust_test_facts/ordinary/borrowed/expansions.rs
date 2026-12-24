//! Follows what macros and computed paths take to the files they name. A path in
//! the body of a macro starts at each file with a call.
use super::super::super::syntax::unexpanded::{
    Call, Defined, Taken as Expanded, Target, Unexpanded, Written, WrittenPath,
};
use super::super::super::syntax::Spot;
use super::super::super::OrdinaryWorkspace;
use super::super::ExternalPaths;
use super::{ends_with, module_files, By, Taken, TakenFiles, UnreadInclude};
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{fx_map, FxHashMap, PathSet};
use proc_macro2::TokenTree;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod callers;
mod names;
mod sites;
use sites::Site;

/// The matcher of each rule of a macro.
type Matchers = Vec<Vec<TokenTree>>;

pub(super) struct Expansions<'a> {
    workspace: &'a OrdinaryWorkspace,
    inventory: &'a PathSet,
    written: Vec<(&'a Path, &'a Written)>,
    texts: Vec<(&'a Path, &'a str)>,
    tokens: FxHashMap<&'a Path, &'a Unexpanded>,
    /// The matchers of each macro that was looked up, by its file and place.
    matchers: RefCell<FxHashMap<(PathBuf, usize), Matchers>>,
    /// Whether any call gives a macro of the repository the name of a file.
    hands_files: bool,
    calls: FxHashMap<&'a str, Vec<(&'a Path, &'a Call)>>,
    defined: FxHashMap<&'a str, Vec<(&'a Path, &'a Defined)>>,
    pub(super) taken: TakenFiles,
    pub(super) unread: Vec<UnreadInclude>,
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
            texts: Vec::new(),
            tokens: fx_map(),
            matchers: RefCell::default(),
            hands_files: false,
            calls: fx_map(),
            defined: fx_map(),
            taken: fx_map(),
            unread: Vec::new(),
        };
        for (file, links) in files {
            if let Some(text) = links.text() {
                found.texts.push((file.as_path(), text));
            }
            let Some(tokens) = links.unexpanded() else {
                continue;
            };
            found.tokens.insert(file.as_path(), tokens);
            let written = tokens.written.iter();
            found
                .written
                .extend(written.map(|one| (file.as_path(), one)));
            for one in &tokens.defined {
                let defined = found.defined.entry(one.name.as_str()).or_default();
                defined.push((file.as_path(), one));
            }
            for call in &tokens.calls {
                let calls = found.calls.entry(call.name.as_str()).or_default();
                calls.push((file.as_path(), call));
            }
        }
        let calls = found.calls.values().flatten();
        let mut handing = calls.filter(|(_, call)| !call.files.is_empty());
        found.hands_files = handing.any(|(_, call)| found.defined.contains_key(call.name.as_str()));
        found
    }

    /// `by` says which packages compile a file, as far as that is known.
    pub(super) fn resolve(&mut self, by: &By) {
        self.taken.clear();
        self.unread.clear();
        for (file, written) in self.written.clone() {
            let sites = match &written.within {
                None => vec![Site::new(file, Spot::default(), Expanded::Unsure, vec![])],
                Some(within) => self.sites(within, file, by, false),
            };
            for mut site in sites {
                if written.within.is_none() {
                    site.spot.clone_from(&written.spot);
                } else {
                    site.spot.below.extend(written.spot.below.iter().cloned());
                }
                match &written.target {
                    Target::Module(module) => {
                        for owned in [false, true] {
                            let files = module_files(site.file, module, self.inventory, owned);
                            self.add(&site, written, Some(owned), files);
                        }
                    }
                    Target::File(_) => self.take(file, written, &site),
                }
            }
        }
        for (file, text) in self.texts.clone() {
            self.text(file, text);
        }
        self.unknown_macros(by);
    }

    fn add(
        &mut self,
        site: &Site<'a>,
        written: &Written,
        start: Option<bool>,
        files: Vec<(PathBuf, bool)>,
    ) {
        let taken = self.taken.entry(site.file.to_path_buf()).or_default();
        taken.extend(files.into_iter().map(|(file, owned)| Taken {
            file,
            owned,
            start,
            child: written.child.clone(),
            spot: site.spot.clone(),
        }));
    }

    fn take(&mut self, file: &'a Path, written: &Written, site: &Site<'a>) {
        let Target::File(path) = &written.target else {
            return;
        };
        let Some(paths) = path.bind(site.bindings.as_ref()) else {
            return self.unreadable(file, written, site, path);
        };
        let mut found = Vec::new();
        for path in paths {
            let base = if path.manifest_relative {
                self.workspace.package_dir(site.file)
            } else {
                site.file.parent()
            };
            let text = path.text().filter(|_| !written.quoted);
            let (Some(base), Some(text)) = (base, text) else {
                self.unreadable(file, written, site, &path);
                continue;
            };
            // A file that is not there is not in the repository.
            let at = normalize_path(&base.join(text));
            found.extend(self.inventory.get(&at).map(|file| (file.clone(), true)));
        }
        self.add(site, written, None, found);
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
            names: BTreeSet::new(),
            below: BTreeSet::new(),
            file: file.to_path_buf(),
            site: site.to_path_buf(),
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
