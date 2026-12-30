//! How the language frontends read files: decode as the compiler does, and
//! record the files that stay unread. See `docs/architecture.md`.
use super::facts::{index_parsed_files, LangFactMap, LangFileFacts};
use crate::codebase::ts_source::{SourceReadOutcome, SourceStore};
use rayon::prelude::*;
use regex::bytes::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::string::FromUtf8Error;
use std::sync::{Arc, OnceLock};

pub(crate) const SERVICE_ANALYSIS: &str = "Symfony services not analyzed: ";

/// The frontend that needed a file. `Queue` is a file matched by queue globs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum SourceLanguage {
    Python,
    Go,
    Rust,
    Ruby,
    Php,
    Java,
    Kotlin,
    Elixir,
    Dart,
    Csharp,
    Queue,
}

/// Read a file, replacing undecodable bytes only where the language's own
/// compiler or runtime accepts them.
#[doc(hidden)]
pub fn read_frontend_source(path: &Path, sources: &SourceStore) -> SourceReadOutcome {
    // The graph decodes C# this way, and queue checks must accept the same files.
    if path.extension().is_some_and(|extension| extension == "cs") {
        return SourceStore::read_any_encoding(Some(sources), path);
    }
    let error = match sources.read_path(path) {
        Ok(source) => return Ok(source),
        Err(error) => error,
    };
    let accepted = error
        .get_ref()
        .and_then(|error| error.downcast_ref::<FromUtf8Error>())
        .is_some_and(|invalid| compiler_accepts(path, invalid.as_bytes()));
    if accepted {
        sources.read_source_path(path)
    } else {
        Err(error)
    }
}

fn compiler_accepts(path: &Path, bytes: &[u8]) -> bool {
    // UTF-16 keeps no readable text when it is decoded as UTF-8.
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return false;
    }
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("go" | "rs" | "ex" | "exs" | "json" | "toml" | "yaml" | "yml") => false,
        Some("py") => python_declares_encoding(bytes),
        // `go.mod` stays lossy: `go list` and `go build` accept non-UTF-8 bytes in it.
        _ => true,
    }
}

/// PEP 263: a comment on line 1 or 2 names the encoding. Without one, or with
/// UTF-8, Python rejects a byte that is not UTF-8.
fn python_declares_encoding(bytes: &[u8]) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let declared = RE
        .get_or_init(|| {
            Regex::new(
                r"(?-u)\A(?:[ \t\x0c\r]*(?:#[^\n]*)?\n)??[ \t\x0c]*#[^\n]*?coding[:=][ \t]*([-_.a-zA-Z0-9]+)",
            )
            .expect("the PEP 263 pattern is valid")
        })
        .captures(bytes);
    declared.is_some_and(|found| {
        let name = found[1].to_ascii_lowercase();
        !name.starts_with(b"utf-8") && !name.starts_with(b"utf8") && !name.starts_with(b"utf_8")
    })
}

/// Read a file the frontend needs, or record why it is missing from the facts.
pub(crate) fn read_or_record(
    path: &Path,
    language: SourceLanguage,
    sources: &SourceStore,
) -> Option<Arc<str>> {
    match read_frontend_source(path, sources) {
        Ok(source) => Some(source),
        Err(error) => {
            sources.record_unread_source(path, language, &error);
            None
        }
    }
}

/// Read a manifest a project may leave out: `Ok(None)` when it does not exist,
/// and its path when it exists but cannot be read.
pub(super) fn read_manifest(
    path: PathBuf,
    language: SourceLanguage,
    sources: &SourceStore,
) -> Result<Option<Arc<str>>, PathBuf> {
    match read_frontend_source(&path, sources) {
        Ok(source) => Ok(Some(source)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => {
            sources.record_unread_source(&path, language, &error);
            Err(path)
        }
    }
}

pub(super) fn collect_files_parallel<F>(
    files: Vec<PathBuf>,
    language: SourceLanguage,
    sources: &SourceStore,
    parse: F,
) -> LangFactMap
where
    F: Fn(&Path, &str) -> LangFileFacts + Sync,
{
    collect_with_details(files, language, sources, |path, source| {
        (parse(path, source), ())
    })
    .0
}

pub(super) fn collect_with_details<T: Send>(
    files: Vec<PathBuf>,
    language: SourceLanguage,
    sources: &SourceStore,
    parse: impl Fn(&Path, &str) -> (LangFileFacts, T) + Sync,
) -> (LangFactMap, Vec<T>) {
    let scanned_files = files.len();
    let parsed: Vec<_> = files
        .into_par_iter()
        .map(|path| match read_or_record(&path, language, sources) {
            Some(source) => Ok(parse(&path, &source)),
            None => Err(path),
        })
        .collect();
    let mut details = Vec::new();
    let mut parsed_files = Vec::new();
    let mut unread_files = BTreeSet::new();
    for file in parsed {
        match file {
            Ok((file, detail)) => {
                parsed_files.push(file);
                details.push(detail);
            }
            Err(path) => {
                unread_files.insert(path);
            }
        }
    }
    let mut facts = index_parsed_files(parsed_files);
    facts.scanned_files = scanned_files;
    facts.unread_files = unread_files;
    (facts, details)
}

impl SourceStore {
    pub(crate) fn record_unread_source(
        &self,
        path: &Path,
        language: SourceLanguage,
        error: &std::io::Error,
    ) {
        // A queue glob can match a link to a folder, which is not a source.
        if error.kind() == ErrorKind::IsADirectory {
            return;
        }
        self.unread_sources
            .get_or_init(Default::default)
            .insert((path.to_owned(), language), error.to_string());
    }

    /// Files a frontend could not read, with the read error of each, for the
    /// languages that `keep` accepts.
    pub(crate) fn unread_sources(
        &self,
        keep: impl Fn(&Path, SourceLanguage) -> bool,
    ) -> BTreeMap<PathBuf, String> {
        self.unread_sources
            .get()
            .into_iter()
            .flat_map(|unread| unread.iter())
            .filter(|entry| keep(&entry.key().0, entry.key().1))
            .map(|entry| (entry.key().0.clone(), entry.value().clone()))
            .collect()
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "source_text_tests.rs"]
mod tests;
