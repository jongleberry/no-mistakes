//! A runner or runtime flag that changes the folder the script is read from.

use super::super::resolve::looks_like_file_path;
use super::{Element, Launch};

/// The folder a launch moves to before it reads its files.
#[derive(Clone, Default)]
pub(super) enum Folder {
    #[default]
    Same,
    Into(String),
    /// A variable, a computed value or an absolute path: no file can be named.
    Unreadable,
}

/// The flags of one program that change its folder.
fn flags_of(program: &str) -> &'static [&'static str] {
    match program {
        "uv" => &["--directory"],
        "env" => &["-C", "--chdir"],
        "pnpm" => &["-C", "--dir"],
        "yarn" | "bunx" | "bun" => &["--cwd"],
        _ => &[],
    }
}

/// Whether any program changes its folder with this flag.
pub(crate) fn is_folder_flag(word: &str) -> bool {
    matches!(word, "-C" | "--dir" | "--cwd" | "--chdir" | "--directory")
}

/// The folder `word` names when it is a folder flag of `program`.
pub(super) fn folder_flag(program: &str, word: &str, next: Option<&Element>) -> Option<Folder> {
    let flags = flags_of(program);
    if flags.contains(&word) {
        return Some(match next {
            Some(Element::Word(value)) => Folder::read(value),
            _ => Folder::Unreadable,
        });
    }
    // `--dir=x`, and `-Cx` for the programs that read `-C`.
    let attached = match word.split_once('=') {
        Some((flag, value)) => flags.contains(&flag).then_some(value),
        None => word
            .strip_prefix("-C")
            .filter(|value| !value.is_empty() && flags.contains(&"-C")),
    };
    attached.map(Folder::read)
}

impl Launch {
    /// Applies the folder a flag of this command named, then the runners'.
    pub(super) fn moved(mut self, outer: &Folder) -> Self {
        let own = std::mem::take(&mut self.folder);
        outer.apply(own.apply(self))
    }

    /// Adds what a later command of the same string names.
    pub(super) fn add(&mut self, later: Self) {
        self.script = self.script.take().or(later.script);
        self.loaded.extend(later.loaded);
        self.unreadable.extend(later.unreadable);
    }

    /// Adds a substitution's launch, which runs whatever the outer one names.
    pub(super) fn run_also(&mut self, inner: Self) {
        match self.script {
            Some(_) => self.loaded.extend(inner.script),
            None => self.script = inner.script,
        }
        self.loaded.extend(inner.loaded);
        self.unreadable.extend(inner.unreadable);
    }
}

impl Folder {
    fn read(value: &str) -> Self {
        let value = value.trim_matches(['"', '\'']);
        if value.is_empty() || value.contains(['$', '`']) || value.starts_with(['/', '~']) {
            Self::Unreadable
        } else {
            Self::Into(value.to_string())
        }
    }

    /// A later program's folder is read from this one.
    pub(super) fn then(self, later: Self) -> Self {
        match (self, later) {
            (Self::Unreadable, _) | (_, Self::Unreadable) => Self::Unreadable,
            (folder, Self::Same) => folder,
            (Self::Same, later) => later,
            (Self::Into(folder), Self::Into(later)) => Self::Into(format!("{folder}/{later}")),
        }
    }

    /// The path of `token` as seen from the folder the launch started in.
    pub(super) fn path(&self, token: &str) -> String {
        match self {
            Self::Into(folder) if !token.starts_with('/') => format!("{folder}/{token}"),
            _ => token.to_string(),
        }
    }

    /// Reads a launch's files from this folder.
    pub(super) fn apply(&self, launch: Launch) -> Launch {
        match self {
            Self::Same => launch,
            Self::Unreadable => {
                let mut unreadable = launch.unreadable;
                // The script was chosen as one; a bare loaded name is a package.
                unreadable.extend(launch.script);
                let loaded = launch.loaded.into_iter();
                unreadable.extend(loaded.filter(|name| looks_like_file_path(name)));
                Launch {
                    unreadable,
                    ..Launch::default()
                }
            }
            Self::Into(_) => Launch {
                script: launch.script.map(|script| self.path(&script)),
                // A bare loaded name is a package, wherever the launch runs.
                loaded: launch
                    .loaded
                    .iter()
                    .filter(|module| looks_like_file_path(module))
                    .map(|module| self.path(module))
                    .collect(),
                unreadable: launch.unreadable,
                folder: Self::Same,
            },
        }
    }
}

/// Tracks `cd` and `pushd` on a flat command line (no `(`, `$(`, or backtick).
pub(super) struct FlatCd {
    enabled: bool,
    pub(super) active: bool,
    pending: bool,
    command_start: bool,
    skip_args: bool,
}

impl FlatCd {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            active: false,
            pending: false,
            command_start: true,
            skip_args: false,
        }
    }

    pub(super) fn observe(&mut self, word: &str) -> bool {
        if !self.enabled {
            return false;
        }
        if self.command_start {
            let trimmed = word.trim_start_matches('{');
            if !trimmed.is_empty()
                && !word.contains('=')
                && !matches!(
                    trimmed,
                    "then" | "do" | "else" | "elif" | "if" | "while" | "until"
                )
            {
                self.command_start = false;
                if matches!(trimmed, "cd" | "pushd") {
                    self.pending = true;
                    self.skip_args = true;
                }
            }
        }
        self.skip_args
    }

    pub(super) fn end_command(&mut self) {
        self.active |= self.pending;
        self.pending = false;
        self.command_start = true;
        self.skip_args = false;
    }
}
