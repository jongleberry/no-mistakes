//! A launch whose folder cannot be read, so the files it names have no edge.

use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct LaunchGap {
    /// File that contains the launch.
    pub spawner: PathBuf,
    /// Line where the launching call or `webServer` property starts.
    pub line: u32,
    /// The files the launch names, as written.
    pub names: Vec<String>,
}

impl LaunchGap {
    pub fn detail(&self) -> String {
        format!(
            "line {} starts `{}` from a folder that cannot be read (a variable, a computed \
             value or an absolute path), so there is no process link; write the folder as a \
             literal relative path",
            self.line,
            self.names.join("`, `")
        )
    }

    /// Whether `file` could be one the launch names: its path ends with the
    /// name, read without its leading `./` and `../`.
    pub fn could_name(&self, file: &Path) -> bool {
        self.names.iter().any(|name| {
            let tail: PathBuf = Path::new(name)
                .components()
                .skip_while(|part| matches!(part, Component::CurDir | Component::ParentDir))
                .collect();
            !tail.as_os_str().is_empty() && file.ends_with(tail)
        })
    }
}
