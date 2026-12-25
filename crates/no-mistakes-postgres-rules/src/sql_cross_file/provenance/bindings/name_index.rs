//! Per-file indexes of the writes to a name and of the functions that element
//! methods call, so that a lookup never scans the file.
use super::Bindings;
use crate::no_unbounded_sql_identifier::rewritten::{rewritten, Rewritten};
use no_mistakes_ts_facts::extract::{
    CallableId, IdentifierWrite, ValueBinding, ValueCall, ValueExpression, ValueFlowFacts,
};
use no_mistakes_ts_facts::fx::FxHashMap;
use std::path::Path;

pub(super) type NameIndex<'a> = FxHashMap<&'a Path, FileNames<'a>>;
type ByName<'a, T> = FxHashMap<usize, FxHashMap<&'a str, T>>;

#[derive(Default)]
pub(super) struct FileNames<'a> {
    writes: ByName<'a, Vec<&'a IdentifierWrite>>,
    overwritten: ByName<'a, &'a ValueBinding>,
    element_calls: FxHashMap<CallableId, &'a ValueCall>,
}

impl<'a> FileNames<'a> {
    fn new(flow: &'a ValueFlowFacts) -> Self {
        let mut names = Self::default();
        for write in &flow.identifier_writes {
            let scope = names.writes.entry(write.scope).or_default();
            scope.entry(&write.name).or_default().push(write);
        }
        for local in &flow.identifiers.overwritten {
            let scope = names.overwritten.entry(local.scope).or_default();
            scope.entry(&local.name).or_insert(local);
        }
        for call in &flow.calls {
            if !matches!(&call.callee, ValueExpression::Member(_, method)
                if ELEMENT_METHODS.contains(&method.as_str()))
            {
                continue;
            }
            for argument in call.arguments.iter() {
                if let ValueExpression::Callable(id) = argument {
                    names.element_calls.entry(*id).or_insert(call);
                }
            }
        }
        names
    }
}

impl<'a> Bindings<'a> {
    fn file_names(&self, file: &Path) -> Option<&FileNames<'a>> {
        let index = self.names.get_or_init(|| {
            let files = self.facts.ts_files();
            files
                .map(|(file, flow)| (file.as_path(), FileNames::new(flow)))
                .collect()
        });
        index.get(file).or_else(|| {
            let normalized = no_mistakes_ts_facts::path_norm::normalize_path(file);
            index.get(normalized.as_path())
        })
    }

    fn writes(&self, file: &Path, scope: usize, name: &str) -> &[&'a IdentifierWrite] {
        self.file_names(file)
            .and_then(|names| names.writes.get(&scope)?.get(name))
            .map_or(&[], Vec::as_slice)
    }

    /// Whether a statement assigns a member of `name`.
    pub(super) fn member_written(&self, file: &Path, scope: usize, name: &str) -> bool {
        let writes = self.writes(file, scope, name);
        writes.iter().any(|write| !write.members.is_empty())
    }

    /// What a `let` that statements write again started with.
    pub(super) fn overwritten(
        &self,
        file: &Path,
        scope: usize,
        name: &str,
    ) -> Option<&'a ValueBinding> {
        let names = self.file_names(file)?;
        names.overwritten.get(&scope)?.get(name).copied()
    }

    /// Every value that a local written again can hold.
    pub fn rewritten(&self, file: &Path, scope: usize, name: &str) -> Option<Rewritten<'a>> {
        rewritten(
            self.writes(file, scope, name),
            self.overwritten(file, scope, name),
        )
    }

    /// The call that runs a function on what a collection holds.
    pub(super) fn element_call(&self, file: &Path, callback: CallableId) -> Option<&'a ValueCall> {
        let names = self.file_names(file)?;
        names.element_calls.get(&callback).copied()
    }
}

/// Methods that call a function with what the receiver holds.
const ELEMENT_METHODS: &[&str] = &[
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flatMap",
    "forEach",
    "map",
    "reduce",
    "reduceRight",
    "some",
    "sort",
    "then",
    "toSorted",
];
