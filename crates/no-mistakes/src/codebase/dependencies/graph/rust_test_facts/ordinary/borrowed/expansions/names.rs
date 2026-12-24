//! Files that are only named: in text that is not Rust, or in the call of a macro
//! from outside the repository. Whether they are compiled is not known.
use super::super::super::super::syntax::unexpanded::{named_files, Call};
use super::super::By;
use super::Expansions;
use crate::codebase::ts_resolver::normalize_path;
use std::collections::BTreeSet;
use std::path::Path;

impl<'a> Expansions<'a> {
    /// Text that is not tokens can name a file of another package.
    pub(super) fn text(&mut self, file: &Path, text: &str) {
        let package = self.workspace.package_dir(file);
        let mut names = BTreeSet::new();
        for other in self.inventory {
            let name = other.file_name().and_then(|name| name.to_str());
            if let Some(name) = name.filter(|name| text.contains(name)) {
                if self.workspace.package_dir(other) != package {
                    names.insert(format!("/{name}"));
                }
            }
        }
        for name in names {
            self.unread(file, file, None, Some(name));
        }
    }

    /// A macro from outside the repository can include a file that a call names.
    pub(super) fn unknown_macros(&mut self, by: &By) {
        let mut unread = Vec::new();
        for &(file, call) in self.calls.values().flatten() {
            let mut defined = self.defined.get(call.name.as_str()).into_iter().flatten();
            let handed = self.hands_files && call.forwards && call.within.is_some();
            let named = !call.files.is_empty() || handed;
            if !named || defined.any(|(at, one)| self.reaches(one, at, file, by)) {
                continue;
            }
            for (site, argument) in self.named_files(file, call, by) {
                let at = normalize_path(&site.parent().unwrap_or(site).join(&argument));
                if self.inventory.contains(&at)
                    && self.workspace.package_dir(&at) != self.workspace.package_dir(site)
                    && !self.has_taken(site, &at)
                {
                    // What follows the last `.` or `..` is the end of the real path.
                    let parts: Vec<_> = argument.split('/').collect();
                    let dots = parts
                        .iter()
                        .rposition(|part| matches!(*part, "" | "." | ".."));
                    let below = parts[dots.map_or(0, |at| at + 1)..].join("/");
                    unread.push((file, site, call.line, format!("/{below}")));
                }
            }
        }
        for (file, site, line, ending) in unread {
            self.unread(file, site, Some(line), Some(ending));
        }
    }

    /// The files that `call` names, each with the file that the path starts at.
    fn named_files(&self, file: &'a Path, call: &'a Call, by: &By) -> Vec<(&'a Path, String)> {
        let Some(within) = &call.within else {
            let files = call.files.iter();
            return files.map(|name| (file, name.clone())).collect();
        };
        let mut found = Vec::new();
        for site in self.sites(within, file, by, call.files.is_empty()) {
            let bindings = site.bindings.as_ref();
            let mut names = call.files.clone();
            match bindings.and_then(|bindings| call.arguments(bindings)) {
                Some(rounds) => {
                    for round in rounds {
                        named_files(round.into_iter().collect(), &mut names);
                    }
                }
                // Which argument it gets is not known, so it can be each file.
                None if call.forwards => names.extend(site.files),
                None => {}
            }
            found.extend(names.into_iter().map(|name| (site.file, name)));
        }
        found
    }

    fn has_taken(&self, file: &Path, target: &Path) -> bool {
        let mut taken = self.taken.get(file).into_iter().flatten();
        taken.any(|taken| taken.file == target)
    }
}
