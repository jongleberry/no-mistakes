use std::io;
use std::path::Path;
use std::sync::Arc;

/// Memoized result of a source read.
pub type SourceReadOutcome = Result<Arc<str>, Arc<io::Error>>;

/// Cached failure while loading a structured document.
#[derive(Debug)]
#[doc(hidden)]
pub enum DocumentLoadError<E> {
    Io(Arc<io::Error>),
    Syntax(Arc<E>),
}

impl<E> Clone for DocumentLoadError<E> {
    fn clone(&self) -> Self {
        match self {
            Self::Io(error) => Self::Io(Arc::clone(error)),
            Self::Syntax(error) => Self::Syntax(Arc::clone(error)),
        }
    }
}

impl<E> DocumentLoadError<E> {
    #[doc(hidden)]
    pub fn is_io(&self) -> bool {
        matches!(self, Self::Io(_))
    }
}

impl<E: std::fmt::Display> std::fmt::Display for DocumentLoadError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "{error}"),
            Self::Syntax(error) => write!(formatter, "{error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for DocumentLoadError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error.as_ref()),
            Self::Syntax(error) => Some(error.as_ref()),
        }
    }
}

/// Cached failure while loading a JSON document.
#[doc(hidden)]
pub type JsonLoadError = DocumentLoadError<serde_json::Error>;

#[doc(hidden)]
pub type JsonParseOutcome = Result<Arc<serde_json::Value>, JsonLoadError>;

/// Package managers accept one leading BOM. Keep the original source intact.
pub fn parse_manifest_json(source: &str) -> serde_json::Result<serde_json::Value> {
    serde_json::from_str(source.strip_prefix('\u{FEFF}').unwrap_or(source))
}

/// Visible file reached through one or more tracked directory links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedDirectoryAlias {
    pub target: std::path::PathBuf,
    pub alias: std::path::PathBuf,
    pub followed: Vec<std::path::PathBuf>,
}

/// Borrowed request-scoped source storage for TypeScript analysis consumers.
pub trait SourceAccess: Send + Sync {
    fn read_path(&self, path: &Path) -> SourceReadOutcome;
    fn read_source_path(&self, path: &Path) -> SourceReadOutcome;
    fn parse_json_path(&self, path: &Path) -> JsonParseOutcome;
    fn contains_visible_path(&self, _path: &Path) -> Option<bool> {
        None
    }
    fn has_directory_links(&self) -> bool {
        false
    }
    fn project_linked_path(&self, _path: &Path) -> Option<std::path::PathBuf> {
        None
    }
    fn project_linked_walk(
        &self,
        _path: &Path,
    ) -> (Vec<std::path::PathBuf>, Vec<std::path::PathBuf>) {
        (Vec::new(), Vec::new())
    }
    fn linked_visible_aliases(&self) -> &[LinkedDirectoryAlias] {
        &[]
    }
}

impl<S: SourceAccess + ?Sized> SourceAccess for Arc<S> {
    fn read_path(&self, path: &Path) -> SourceReadOutcome {
        self.as_ref().read_path(path)
    }

    fn read_source_path(&self, path: &Path) -> SourceReadOutcome {
        self.as_ref().read_source_path(path)
    }

    fn parse_json_path(&self, path: &Path) -> JsonParseOutcome {
        self.as_ref().parse_json_path(path)
    }

    fn contains_visible_path(&self, path: &Path) -> Option<bool> {
        self.as_ref().contains_visible_path(path)
    }

    fn has_directory_links(&self) -> bool {
        self.as_ref().has_directory_links()
    }

    fn project_linked_path(&self, path: &Path) -> Option<std::path::PathBuf> {
        self.as_ref().project_linked_path(path)
    }

    fn project_linked_walk(
        &self,
        path: &Path,
    ) -> (Vec<std::path::PathBuf>, Vec<std::path::PathBuf>) {
        self.as_ref().project_linked_walk(path)
    }

    fn linked_visible_aliases(&self) -> &[LinkedDirectoryAlias] {
        self.as_ref().linked_visible_aliases()
    }
}

/// Read through a prepared store, or directly from disk when compatibility callers omit one.
pub fn read_prepared_or_open(sources: Option<&dyn SourceAccess>, path: &Path) -> SourceReadOutcome {
    let indexable = no_mistakes_ts_facts::extract::is_indexable(path);
    match sources {
        Some(store) if indexable => store.read_source_path(path),
        Some(store) => store.read_path(path),
        None if indexable => read_lossy_arc(path).map_err(Arc::new),
        None => read_utf8_arc(path).map_err(Arc::new),
    }
}

fn read_utf8_arc(path: &Path) -> io::Result<Arc<str>> {
    let bytes = std::fs::read(path)?;
    let string = String::from_utf8(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    Ok(Arc::from(string))
}

fn read_lossy_arc(path: &Path) -> io::Result<Arc<str>> {
    let bytes = std::fs::read(path)?;
    match String::from_utf8(bytes) {
        Ok(text) => Ok(Arc::from(text)),
        Err(error) => Ok(Arc::from(
            String::from_utf8_lossy(error.as_bytes()).as_ref(),
        )),
    }
}

#[cfg(test)]
mod tests;
