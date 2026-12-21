use tree_sitter::Node;

/// A syntax recovery range recorded by a tree-sitter native frontend.
/// Preserves enclosing declaration scope so a malformed unrelated sibling
/// declaration cannot invalidate a healthy selected call.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NativeSyntaxGap {
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_line: u32,
    pub end_line: u32,
    pub enclosing_scope: Option<String>,
    pub affects_file_scope: bool,
    pub message: String,
}

impl NativeSyntaxGap {
    /// Returns true if this syntax gap can affect a call at `byte_offset`
    /// inside `caller_scope`.
    pub fn is_relevant_to(&self, caller_scope: Option<&str>, byte_offset: usize) -> bool {
        if self.affects_file_scope {
            return true;
        }
        if self.start_byte <= byte_offset && byte_offset <= self.end_byte {
            return true;
        }
        match (self.enclosing_scope.as_deref(), caller_scope) {
            (None, _) => true,
            (Some(gap_scope), Some(caller)) => scope_contains(gap_scope, caller),
            (Some(_), None) => false,
        }
    }
}

fn scope_contains(ancestor: &str, scope: &str) -> bool {
    if ancestor == scope {
        return true;
    }
    let Some(rest) = scope.strip_prefix(ancestor) else {
        return false;
    };
    rest.starts_with("::") || rest.starts_with('.') || rest.starts_with('/')
}

/// Collect top-most `ERROR` and `MISSING` recovery ranges from a tree-sitter tree.
/// `scope_for_node` maps an error/missing node to `(enclosing_scope, affects_file_scope)`.
pub(crate) fn collect_tree_syntax_gaps(
    root: Node<'_>,
    scope_for_node: impl Fn(Node<'_>) -> (Option<String>, bool),
) -> Vec<NativeSyntaxGap> {
    if !root.has_error() {
        return Vec::new();
    }
    let mut gaps = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if !node.has_error() && !node.is_error() && !node.is_missing() {
            continue;
        }
        if node.is_error() || node.is_missing() {
            let (enclosing_scope, affects_file_scope) = scope_for_node(node);
            let message = if node.is_missing() {
                format!("missing syntax token `{}`", node.kind())
            } else {
                "syntax error recovery range".to_string()
            };
            gaps.push(NativeSyntaxGap {
                start_byte: node.start_byte(),
                end_byte: node.end_byte(),
                start_line: node.start_position().row as u32 + 1,
                end_line: node.end_position().row as u32 + 1,
                enclosing_scope,
                affects_file_scope,
                message,
            });
            continue;
        }
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();
        for child in children.into_iter().rev() {
            stack.push(child);
        }
    }
    gaps.sort_by(|left, right| {
        (
            left.start_byte,
            left.end_byte,
            left.start_line,
            left.end_line,
            &left.enclosing_scope,
            left.affects_file_scope,
            &left.message,
        )
            .cmp(&(
                right.start_byte,
                right.end_byte,
                right.start_line,
                right.end_line,
                &right.enclosing_scope,
                right.affects_file_scope,
                &right.message,
            ))
    });
    gaps.dedup();
    gaps
}

/// Returns true if `node` itself contains a syntax error or sits inside an `ERROR` node.
pub(crate) fn node_in_syntax_error(node: Node<'_>) -> bool {
    if node.is_error() || node.is_missing() || node.has_error() {
        return true;
    }
    let mut current = node.parent();
    while let Some(parent) = current {
        if parent.is_error() || parent.is_missing() {
            return true;
        }
        current = parent.parent();
    }
    false
}

/// Walk a lexical block-parent chain from `start_block` outward, returning the
/// innermost binding matching `predicate`.
pub(crate) fn lookup_scoped_binding<'a, T>(
    block_parents: &[Option<usize>],
    start_block: usize,
    bindings: &'a [T],
    predicate: impl Fn(&T, usize) -> bool,
) -> Option<&'a T> {
    let mut block = Some(start_block);
    while let Some(id) = block {
        if let Some(found) = bindings.iter().rev().find(|b| predicate(b, id)) {
            return Some(found);
        }
        block = block_parents.get(id).copied().flatten();
    }
    None
}

pub(crate) struct NativeCallSiteInput<'a> {
    pub file: &'a std::path::Path,
    pub caller: Option<String>,
    pub line: u32,
    pub offset: u32,
    pub invocation: crate::codebase::dependencies::extract::InvocationKind,
    pub source_callee: String,
    pub target: crate::codebase::dependencies::graph::ResolvedCallTarget,
    pub repo_target: Option<(std::path::PathBuf, String)>,
}

/// Record a resolved native call site and emit an `EdgeKind::Call` edge only
/// when the target is a proven repository callable within `traversal`.
pub(crate) fn push_native_call_site(
    input: NativeCallSiteInput<'_>,
    traversal: crate::codebase::dependencies::graph::CallTraversal,
    interner: &crate::codebase::analysis_session::PathInterner,
    edges: &mut Vec<crate::codebase::dependencies::graph::Edge>,
    sites: &mut Vec<crate::codebase::dependencies::graph::ResolvedCallSite>,
) {
    use crate::codebase::dependencies::graph::{CallTraversal, EdgeKind, NodeId, ResolvedCallSite};
    let target_node = input.repo_target.as_ref().and_then(|(t_file, t_scope)| {
        (traversal != CallTraversal::File || t_file.as_path() == input.file)
            .then(|| NodeId::symbol_in(interner, t_file, t_scope))
    });
    if let Some(ref dest) = target_node {
        let src = input.caller.as_deref().map_or_else(
            || NodeId::file_in(interner, input.file),
            |scope| NodeId::symbol_in(interner, input.file, scope),
        );
        edges.push((src, dest.clone(), EdgeKind::Call));
    }
    sites.push(ResolvedCallSite {
        file: input.file.to_path_buf(),
        caller: input.caller,
        caller_id: None,
        line: input.line,
        offset: input.offset,
        invocation: input.invocation,
        source_callee: input.source_callee,
        target: input.target,
        alternatives: Vec::new(),
        returned_from: Vec::new(),
        typed_from: Vec::new(),
        returned_member_from: Vec::new(),
        target_node,
    });
}
