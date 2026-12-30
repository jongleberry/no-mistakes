//! Resolve only names present in the parsed imports. The target must belong
//! to this frontend's file set, including its package and build filters.
use super::{push_file_edges, Edge, EdgeKind, LangFactMap, LinkedInputs, PathInterner};
use crate::codebase::lang_frontends::CollectedLangFacts;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

pub(super) fn emit(
    links: &LinkedInputs,
    facts: &CollectedLangFacts,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    linked_python::emit(links, &facts.python, edges, interner);
}

#[path = "linked_python.rs"]
mod linked_python;
