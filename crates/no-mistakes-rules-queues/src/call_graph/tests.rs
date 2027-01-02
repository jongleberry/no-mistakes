use super::{CallCandidateRef, CallSiteView, CallTargetKind, KnownTargetRef, SymbolNodeRef};
use no_mistakes_ts_facts::extract::{CallableId, InvocationKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub(crate) struct TestSymbolNode {
    pub file: PathBuf,
    pub scope: String,
    pub callable_id: Option<CallableId>,
}

impl TestSymbolNode {
    pub(crate) fn as_ref(&self) -> SymbolNodeRef<'_> {
        SymbolNodeRef {
            file: &self.file,
            scope: &self.scope,
            callable_id: self.callable_id,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum TestKnownTarget {
    Global {
        name: String,
    },
    ModuleExport {
        specifier: String,
        export_path: String,
        repository_target: Option<(PathBuf, String)>,
        callable_id: Option<CallableId>,
    },
    RepositoryFunction {
        file: PathBuf,
        scope: String,
    },
}

impl TestKnownTarget {
    pub(crate) fn as_ref(&self) -> KnownTargetRef<'_> {
        match self {
            Self::Global { name } => KnownTargetRef::Global { name },
            Self::ModuleExport {
                specifier,
                export_path,
                repository_target,
                callable_id,
            } => KnownTargetRef::ModuleExport {
                specifier,
                export_path,
                repository_target: repository_target
                    .as_ref()
                    .map(|(file, scope)| (file.as_path(), scope.as_str())),
                callable_id: *callable_id,
            },
            Self::RepositoryFunction { file, scope } => {
                KnownTargetRef::RepositoryFunction { file, scope }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct TestCallCandidate {
    pub target: TestKnownTarget,
    pub symbol_node: Option<TestSymbolNode>,
}

#[derive(Clone, Debug)]
pub(crate) enum TestCallTarget {
    Global {
        name: String,
    },
    ModuleExport {
        specifier: String,
        export_path: String,
        repository_target: Option<(PathBuf, String)>,
        callable_id: Option<CallableId>,
    },
    RepositoryFunction {
        file: PathBuf,
        scope: String,
    },
    Alternatives {
        known: Vec<TestCallCandidate>,
        has_unknown: bool,
    },
    Unknown,
}

#[derive(Clone, Debug)]
pub(crate) struct TestCallSite {
    pub file: PathBuf,
    pub caller_id: Option<CallableId>,
    pub line: u32,
    pub offset: u32,
    pub invocation: InvocationKind,
    pub source_callee: String,
    pub target: TestCallTarget,
    pub alternatives: Vec<TestCallSite>,
    pub returned_from: Vec<(Arc<str>, Arc<str>)>,
    pub typed_from: Vec<(Arc<str>, Arc<str>)>,
    pub returned_member_from: Vec<(Arc<str>, Arc<str>, Arc<str>)>,
    pub symbol_node: Option<TestSymbolNode>,
}

impl TestCallSite {
    pub(crate) fn simple(
        file: PathBuf,
        line: u32,
        offset: u32,
        callee: &str,
        target: TestCallTarget,
    ) -> Self {
        Self {
            file,
            caller_id: None,
            line,
            offset,
            invocation: InvocationKind::Call,
            source_callee: callee.to_owned(),
            target,
            alternatives: Vec::new(),
            returned_from: Vec::new(),
            typed_from: Vec::new(),
            returned_member_from: Vec::new(),
            symbol_node: None,
        }
    }
}

pub(crate) struct TestTargetsIter<'a> {
    single: Option<CallCandidateRef<'a>>,
    alternatives: std::slice::Iter<'a, TestCallCandidate>,
}

impl<'a> Iterator for TestTargetsIter<'a> {
    type Item = CallCandidateRef<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        self.single.take().or_else(|| {
            self.alternatives.next().map(|candidate| CallCandidateRef {
                target: candidate.target.as_ref(),
                symbol_node: candidate.symbol_node.as_ref().map(TestSymbolNode::as_ref),
            })
        })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = usize::from(self.single.is_some()) + self.alternatives.len();
        (len, Some(len))
    }
}

impl ExactSizeIterator for TestTargetsIter<'_> {}

impl CallSiteView for TestCallSite {
    type TargetsIter<'a> = TestTargetsIter<'a>;

    fn file(&self) -> &Path {
        &self.file
    }

    fn caller_id(&self) -> Option<CallableId> {
        self.caller_id
    }

    fn line(&self) -> u32 {
        self.line
    }

    fn offset(&self) -> u32 {
        self.offset
    }

    fn invocation(&self) -> InvocationKind {
        self.invocation
    }

    fn source_callee(&self) -> &str {
        &self.source_callee
    }

    fn target_kind(&self) -> CallTargetKind<'_> {
        match &self.target {
            TestCallTarget::Global { name } => CallTargetKind::Global { name },
            TestCallTarget::ModuleExport {
                specifier,
                export_path,
                ..
            } => CallTargetKind::ModuleExport {
                specifier,
                export_path,
            },
            TestCallTarget::RepositoryFunction { file, scope } => {
                CallTargetKind::RepositoryFunction { file, scope }
            }
            TestCallTarget::Alternatives { .. } => CallTargetKind::Alternatives,
            TestCallTarget::Unknown => CallTargetKind::Unknown,
        }
    }

    fn alternatives(&self) -> &[Self] {
        &self.alternatives
    }

    fn has_unknown_target(&self) -> bool {
        match &self.target {
            TestCallTarget::Unknown => true,
            TestCallTarget::Alternatives { has_unknown, .. } => *has_unknown,
            _ => false,
        }
    }

    fn targets(&self) -> Self::TargetsIter<'_> {
        match &self.target {
            TestCallTarget::Alternatives { known, .. } => TestTargetsIter {
                single: None,
                alternatives: known.iter(),
            },
            TestCallTarget::Global { name } => TestTargetsIter {
                single: Some(CallCandidateRef {
                    target: KnownTargetRef::Global { name },
                    symbol_node: self.symbol_node.as_ref().map(TestSymbolNode::as_ref),
                }),
                alternatives: [].iter(),
            },
            TestCallTarget::ModuleExport {
                specifier,
                export_path,
                repository_target,
                callable_id,
            } => TestTargetsIter {
                single: Some(CallCandidateRef {
                    target: KnownTargetRef::ModuleExport {
                        specifier,
                        export_path,
                        repository_target: repository_target
                            .as_ref()
                            .map(|(file, scope)| (file.as_path(), scope.as_str())),
                        callable_id: *callable_id,
                    },
                    symbol_node: self.symbol_node.as_ref().map(TestSymbolNode::as_ref),
                }),
                alternatives: [].iter(),
            },
            TestCallTarget::RepositoryFunction { file, scope } => TestTargetsIter {
                single: Some(CallCandidateRef {
                    target: KnownTargetRef::RepositoryFunction { file, scope },
                    symbol_node: self.symbol_node.as_ref().map(TestSymbolNode::as_ref),
                }),
                alternatives: [].iter(),
            },
            TestCallTarget::Unknown => TestTargetsIter {
                single: None,
                alternatives: [].iter(),
            },
        }
    }

    fn returned_from(&self) -> &[(Arc<str>, Arc<str>)] {
        &self.returned_from
    }

    fn typed_from(&self) -> &[(Arc<str>, Arc<str>)] {
        &self.typed_from
    }

    fn returned_member_from(&self) -> &[(Arc<str>, Arc<str>, Arc<str>)] {
        &self.returned_member_from
    }
}
