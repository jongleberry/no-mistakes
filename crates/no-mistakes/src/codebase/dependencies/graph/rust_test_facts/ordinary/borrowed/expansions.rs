//! Follows what macros and computed paths take to the files they name. A path in
//! the body of a macro starts at each file with a call.
use super::super::super::syntax::unexpanded::{Call, Target, Written};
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

/// A file where something is expanded, with the arguments of the call.
#[derive(Clone, Copy)]
struct Site<'a> {
    file: &'a Path,
    call: Option<&'a Call>,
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
                None => vec![Site { file, call: None }],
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
            match &call.within {
                None => sites.push(Site {
                    file,
                    call: Some(call),
                }),
                Some(outer) => {
                    sites.extend(self.sites(outer, around).into_iter().map(|site| Site {
                        call: if call.forwards { site.call } else { Some(call) },
                        ..site
                    }))
                }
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
        let Some(base) = base else {
            return self.unread(file, site.file, Some(written.line), path.ending());
        };
        let named = |argument: &str| {
            let at = normalize_path(&base.join(path.fill(argument)?));
            self.inventory.get(&at).cloned()
        };
        let arguments = site.call.map(|call| call.arguments.as_slice());
        let (found, known): (Vec<_>, bool) = match (path.arguments(), path.fill("")) {
            (0, Some(_)) => (named("").into_iter().collect(), true),
            (count, Some(_)) => {
                let arguments = arguments.unwrap_or_default();
                let found = arguments.iter().filter_map(|one| named(one)).collect();
                // One plain argument is the whole of the part that is missing,
                // so a file that is not there is not in the repository.
                let plain = site.call.is_some_and(|call| call.plain);
                (found, count == 1 && plain && !arguments.is_empty())
            }
            (_, None) => {
                let Some(ending) = path.ending() else {
                    return self.unread(file, site.file, Some(written.line), None);
                };
                let files = self.inventory.iter();
                let found: Vec<_> = files.filter(|at| ends_with(at, &ending)).cloned().collect();
                // Which one it is only counts when it can be another package's.
                let package = self.workspace.package_dir(site.file);
                let known = found.len() < 2
                    || found
                        .iter()
                        .all(|at| self.workspace.package_dir(at) == package);
                (if known { found } else { Vec::new() }, known)
            }
        };
        if found.is_empty() && !known {
            self.unread(file, site.file, Some(written.line), path.ending());
        }
        let found = found.into_iter().map(|file| (file, true));
        self.taken.entry(site.file).or_default().extend(found);
    }

    fn unread(&mut self, file: &Path, site: &Path, line: Option<usize>, ends_with: Option<String>) {
        let package = self.workspace.package_dir(site).map(Path::to_path_buf);
        self.unread.push(UnreadInclude {
            file: file.to_path_buf(),
            line,
            package,
            package_name: None,
            ends_with,
        });
    }
}
