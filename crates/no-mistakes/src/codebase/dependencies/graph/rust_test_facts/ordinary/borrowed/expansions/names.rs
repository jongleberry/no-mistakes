//! Files that are only named: in text that is not Rust, or in the call of a macro
//! from outside the repository. Whether they are compiled is not known.
use super::super::By;
use super::Expansions;
use crate::codebase::ts_resolver::normalize_path;
use std::collections::BTreeSet;
use std::path::Path;

impl Expansions<'_> {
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
            if call.within.is_some() || defined.any(|(at, one)| self.reaches(one, at, file, by)) {
                continue;
            }
            for argument in &call.arguments {
                let at = normalize_path(&file.parent().unwrap_or(file).join(argument));
                if self.inventory.contains(&at)
                    && self.workspace.package_dir(&at) != self.workspace.package_dir(file)
                    && !self.takes(file, &at)
                {
                    let below = argument.trim_start_matches("../");
                    unread.push((file, call.line, format!("/{below}")));
                }
            }
        }
        for (file, line, ending) in unread {
            self.unread(file, file, Some(line), Some(ending));
        }
    }

    fn takes(&self, file: &Path, target: &Path) -> bool {
        let mut taken = self.taken.get(file).into_iter().flatten();
        taken.any(|taken| taken.file == target)
    }
}
