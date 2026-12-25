//! Tells which Swift types are XCTest classes, over all files of one rule.
use rustc_hash::FxHashMap;
use std::path::PathBuf;

mod declarations;
mod report;

pub use declarations::FileTypes;
pub(crate) use declarations::Owner;
use declarations::Subject;
pub(crate) use report::unknown_type;

/// The types of one file and what its rule read, or why it does not parse.
pub type Parsed<T> = Result<(FileTypes, T), String>;

const XCTEST_CASE: &str = "XCTestCase";

/// SDK types that a class in a test file commonly names first, and that are
/// never test classes. A name missing here is unknown, not wrong.
const KNOWN_OTHER_TYPES: &[&str] = &[
    "Any",
    "AnyObject",
    "CaseIterable",
    "Codable",
    "Collection",
    "Comparable",
    "CustomDebugStringConvertible",
    "CustomStringConvertible",
    "Decodable",
    "Encodable",
    "Equatable",
    "Error",
    "Hashable",
    "Identifiable",
    "IteratorProtocol",
    "LocalizedError",
    "NSCoding",
    "NSCopying",
    "NSObject",
    "NSObjectProtocol",
    "NSSecureCoding",
    "ObservableObject",
    "Operation",
    "RawRepresentable",
    "Sendable",
    "Sequence",
    "Thread",
    "URLProtocol",
    "URLSessionDataDelegate",
    "URLSessionDelegate",
    "URLSessionTaskDelegate",
    "XCTestExpectation",
    "XCTestObservation",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Yes,
    No,
    Unknown(Gap),
}

/// The name at which following the bases stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Gap {
    Undeclared(String),
    Ambiguous(String),
}

/// One file's view of the types that all files declare.
pub(crate) struct Scope<'a> {
    types: &'a FxHashMap<String, Vec<(usize, Subject)>>,
    file: usize,
    pub(crate) imports_xctest: bool,
}

/// Indexes the types of every parsed file, then judges each file with them.
pub(crate) fn judge_files<T, U>(
    parsed: Vec<(PathBuf, Parsed<T>)>,
    judge: impl Fn(T, &Scope<'_>) -> U,
) -> FxHashMap<PathBuf, Result<U, String>> {
    let mut types: FxHashMap<String, Vec<(usize, Subject)>> = FxHashMap::default();
    for (file, (_, result)) in parsed.iter().enumerate() {
        let Ok((declared, _)) = result else { continue };
        for (name, subject) in &declared.declared {
            let entry = types.entry(name.clone()).or_default();
            entry.push((file, subject.clone()));
        }
    }
    parsed
        .into_iter()
        .enumerate()
        .map(|(file, (path, result))| {
            let judged = result.map(|(declared, value)| {
                let scope = Scope {
                    types: &types,
                    file,
                    imports_xctest: declared.imports_xctest,
                };
                judge(value, &scope)
            });
            (path, judged)
        })
        .collect()
}

impl Scope<'_> {
    pub(crate) fn verdict(&self, owner: &Owner) -> Verdict {
        match &owner.subject {
            Subject::Other => Verdict::No,
            Subject::Inherits(base) => self.resolve(base, self.file, &mut Vec::new()),
            // XCTest runs the tests of subclasses, not those of its own class.
            Subject::Extends if last_segment(&owner.name) == XCTEST_CASE => Verdict::No,
            Subject::Extends => self.resolve(&owner.name, self.file, &mut Vec::new()),
        }
    }

    fn resolve<'s>(&'s self, name: &'s str, file: usize, seen: &mut Vec<&'s str>) -> Verdict {
        let short = last_segment(name);
        if short == XCTEST_CASE {
            return Verdict::Yes;
        }
        let Some(declared) = self.types.get(short) else {
            return if KNOWN_OTHER_TYPES.contains(&short) {
                Verdict::No
            } else {
                Verdict::Unknown(Gap::Undeclared(name.to_string()))
            };
        };
        if seen.contains(&short) {
            return Verdict::Unknown(Gap::Undeclared(name.to_string()));
        }
        seen.push(short);
        // A file's own type hides one of the same name from another target.
        let own = declared.iter().any(|(at, _)| *at == file);
        let mut verdicts = declared
            .iter()
            .filter(|(at, _)| !own || *at == file)
            .map(|(at, subject)| match subject {
                Subject::Inherits(base) => self.resolve(base, *at, seen),
                Subject::Other | Subject::Extends => Verdict::No,
            })
            .collect::<Vec<_>>();
        seen.pop();
        let first = verdicts.swap_remove(0);
        if verdicts.iter().any(|verdict| *verdict != first) {
            return Verdict::Unknown(Gap::Ambiguous(name.to_string()));
        }
        // `Vendor.Base` can be another type than the `Base` found here.
        let foreign = name
            .rsplit_once('.')
            .is_some_and(|(outer, _)| !self.types.contains_key(last_segment(outer)));
        if foreign && first == Verdict::No {
            return Verdict::Unknown(Gap::Undeclared(name.to_string()));
        }
        first
    }
}

fn last_segment(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name).trim()
}
