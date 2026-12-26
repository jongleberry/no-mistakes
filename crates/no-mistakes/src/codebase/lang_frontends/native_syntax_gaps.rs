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
        (self.start_byte <= byte_offset && byte_offset <= self.end_byte)
            || self.affects_scope(caller_scope)
    }

    pub(crate) fn affects_scope(&self, caller_scope: Option<&str>) -> bool {
        self.affects_file_scope
            || match (self.enclosing_scope.as_deref(), caller_scope) {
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
    if !no_mistakes_rule_kernel::syntax::has_syntax_error(root) {
        return Vec::new();
    }
    let mut gaps = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if !no_mistakes_rule_kernel::syntax::has_syntax_error(node) {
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
        for idx in (0..node.child_count()).rev() {
            if let Some(child) = node.child(idx) {
                stack.push(child);
            }
        }
    }
    gaps.sort_by(|a, b| {
        (
            a.start_byte,
            a.end_byte,
            a.start_line,
            a.end_line,
            &a.enclosing_scope,
            a.affects_file_scope,
            &a.message,
        )
            .cmp(&(
                b.start_byte,
                b.end_byte,
                b.start_line,
                b.end_line,
                &b.enclosing_scope,
                b.affects_file_scope,
                &b.message,
            ))
    });
    gaps.dedup();
    gaps
}

/// Returns true if `node` itself contains a syntax error or sits inside an `ERROR` node.
pub(crate) fn node_in_syntax_error(node: Node<'_>) -> bool {
    if no_mistakes_rule_kernel::syntax::has_syntax_error(node) {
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

/// Resolve `(enclosing_scope, affects_file_scope)` for a tree-sitter error node
/// using declaration scopes recorded during the AST walk. Remembers the first
/// enclosing scope in `decl_scopes` and keeps walking to the root so enclosing
/// container/function bodies keep `affects_file_scope` false.
pub(crate) fn scoped_decl_node_scope(
    node: Node<'_>,
    decl_scopes: &crate::fx::FxHashMap<usize, String>,
    body_kinds: &[&str],
    file_scope_kinds: &[&str],
) -> (Option<String>, bool) {
    let (mut found_scope, mut inside_body, mut current) = (None, false, node.parent());
    while let Some(parent) = current {
        let kind = parent.kind();
        if body_kinds.contains(&kind) {
            inside_body = true;
        } else if file_scope_kinds.contains(&kind) {
            return (None, true);
        } else if found_scope.is_none() {
            found_scope = decl_scopes.get(&parent.id()).cloned();
        }
        current = parent.parent();
    }
    match found_scope {
        Some(scope) => (Some(scope), !inside_body),
        None => (None, true),
    }
}

pub(crate) use super::scoped_binding_index::ScopedBindingIndex;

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
