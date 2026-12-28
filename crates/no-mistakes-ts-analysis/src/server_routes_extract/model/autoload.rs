use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Autoload {
    pub parent: String,
    pub line: usize,
    pub dir: Option<PathBuf>,
    pub options: Option<DirectoryOptions>,
}

#[derive(Debug, Clone)]
pub struct DirectoryOptions {
    pub prefix: Option<String>,
    pub outer: String,
    pub encapsulate: bool,
    pub append: bool,
    pub directories: bool,
    pub params: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PluginScope {
    #[default]
    Encapsulated,
    Parent,
    Unknown,
}

impl Autoload {
    pub fn mount_under(&mut self, child: &str, parent: &str, prefix: Option<&str>) {
        if self.parent != child {
            return;
        }
        self.parent = parent.to_owned();
        if let (Some(path), Some(opts)) = (prefix, &mut self.options) {
            opts.outer = super::super::normalize::join_paths_for_matching(path, &opts.outer);
        } else {
            self.options = None;
        }
    }
}
