//! A command path with a variable, such as `"$DIR/x.sh"`.

use super::resolve::{started_by, Run};
use super::under::is_shell;
use super::{unwrapped, Hit};

impl Run<'_, '_> {
    /// With a literal file name, the path is read as that file. The command
    /// itself then still needs an `except` entry, also when it is a launcher
    /// that starts the wrapper: only its name is known.
    pub(super) fn variable_path(&self, index: usize, hits: &mut Vec<Hit>) {
        let Some(name) = self.words.file_name(index) else {
            let word = &self.words.words[index];
            let reason = "the command name is only known at run time";
            return self.script.report(word, Some(reason.into()), None, hits);
        };
        if is_shell(name) {
            return self.shell(index, name, hits);
        }
        let before = unwrapped(hits);
        if let Some(launcher) = started_by(name, false) {
            self.launched(index, name, &launcher, false, hits);
        }
        if unwrapped(hits) == before {
            self.external(index, None, hits);
        }
    }
}
