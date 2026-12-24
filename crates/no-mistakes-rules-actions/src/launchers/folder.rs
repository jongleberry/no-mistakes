//! The folder an option moves the started command to.

use super::Launcher;

impl Launcher {
    /// The folder that the option `word`, followed by `next`, moves to.
    pub(crate) fn folder<'a>(&self, word: &'a str, next: Option<&'a str>) -> Option<&'a str> {
        if let Some((long, value)) = word.split_once('=') {
            if self.folders.contains(&long) {
                return Some(value);
            }
        }
        if self.folders.contains(&word) {
            return next;
        }
        // `-Cdir`, and clusters such as `-iC dir`.
        let cluster = word
            .strip_prefix('-')
            .filter(|rest| !rest.starts_with('-'))?;
        for (index, letter) in cluster.char_indices() {
            let short = format!("-{letter}");
            if self.values.contains(&short.as_str()) {
                let attached = &cluster[index + letter.len_utf8()..];
                let value = Some(attached).filter(|rest| !rest.is_empty()).or(next);
                return value.filter(|_| self.folders.contains(&short.as_str()));
            }
        }
        None
    }
}
