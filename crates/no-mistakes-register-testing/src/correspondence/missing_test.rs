use super::{messages, Application, Path};
use no_mistakes_core::codebase::ts_source::relative_slash_path;

impl Application<'_> {
    /// Says that a source has no test, and names a path where one would count.
    pub(super) fn missing_test(&self, file: &Path) -> String {
        let (problem, fix) = (messages::SOURCE_LOCATION, messages::SOURCE_LOCATION_FIX);
        let suggested = self
            .package(file)
            .and_then(|package| self.layout.suggested_test(file, package));
        match suggested {
            Some(test) => format!(
                "{problem}{fix}, for example {}",
                relative_slash_path(self.root, &test)
            ),
            None => format!("{problem}{fix}, or exclude the file"),
        }
    }
}
