use super::kind::Frontend;
use super::view::{Facts, View};
use crate::codebase::dependencies::graph::{same_jvm_namespace, EdgeKind};
use crate::codebase::lang_frontends::{CorrespondenceFacts, LangFactMap, LangFileFacts};
use std::path::{Path, PathBuf};

pub(super) struct Siblings<'a> {
    pub symbols: &'a CorrespondenceFacts,
    target: &'a LangFileFacts,
    other: &'a LangFactMap,
    kind: EdgeKind,
}

pub(super) fn siblings<'a>(view: &'a View, declaration: &Path) -> Option<Siblings<'a>> {
    let Facts::Lang(all, project, _) = &view.facts else {
        return None;
    };
    let (other, kind) = match view.frontend() {
        Frontend::Java => (&all.kotlin, EdgeKind::KotlinReference),
        Frontend::Kotlin => (&all.java, EdgeKind::JavaReference),
        _ => return None,
    };
    let target = project(all).files.get(declaration)?;
    Some(Siblings {
        symbols: view
            .jvm_symbols
            .get_or_init(|| CorrespondenceFacts::siblings(all, &view.sources, target)),
        target,
        other,
        kind,
    })
}

impl<'a> Siblings<'a> {
    // Check imports and type uses using the caller's language.
    pub(super) fn users(self, name: &'a str) -> impl Iterator<Item = PathBuf> + 'a {
        let paths = self
            .target
            .package
            .as_ref()
            .filter(|_| self.target.declarations.iter().any(|decl| decl == name))
            .and_then(|package| self.other.files_by_package.get(package));
        paths
            .into_iter()
            .flatten()
            .filter(move |&path| {
                let file = &self.other.files[path];
                same_jvm_namespace(file, self.target, name, self.kind, self.symbols)
            })
            .cloned()
    }
}

pub(super) fn unread(view: &View, primary: &LangFactMap) -> Vec<PathBuf> {
    let mut files = primary.unread_files.iter().cloned().collect::<Vec<_>>();
    if let Facts::Lang(all, _, _) = &view.facts {
        match view.frontend() {
            Frontend::Java => files.extend(all.kotlin.unread_files.iter().cloned()),
            Frontend::Kotlin => files.extend(all.java.unread_files.iter().cloned()),
            _ => {}
        }
    }
    files
}
