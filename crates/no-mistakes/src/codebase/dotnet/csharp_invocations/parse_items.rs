use super::parse::WalkCtx;
use super::parse_helpers::{
    callable_ident_name, callable_type_arity, clean_ident, parameter_signature,
    qualified_type_name, record_parameters,
};
use super::parse_receiver::extract_receiver;
use super::types::{
    CSharpCallKind, CSharpCallableDecl, CSharpFileInvocations, CSharpInvocation,
    CSharpLocalBinding, CSharpLocalKind,
};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::lang_frontends::native_syntax_gaps::node_in_syntax_error;
use crate::fx::{fx_map, FxHashMap};
use tree_sitter::Node;

pub(super) fn disambiguate_overloads(out: &mut CSharpFileInvocations) {
    let mut total: FxHashMap<String, usize> = fx_map();
    let mut by_arity: FxHashMap<(String, usize), usize> = fx_map();
    for decl in &out.decls {
        *total.entry(decl.base_scope.clone()).or_insert(0) += 1;
        *by_arity.entry((decl.base_scope.clone(), decl.type_arity)).or_insert(0) += 1;
    }
    let mut seen: FxHashMap<String, usize> = fx_map();
    for decl in &mut out.decls {
        if total.get(&decl.base_scope).copied().unwrap_or(0) <= 1 {
            continue;
        }
        let arity_count = by_arity
            .get(&(decl.base_scope.clone(), decl.type_arity))
            .copied()
            .unwrap_or(0);
        let type_suffix = if decl.type_arity > 0 {
            format!("<{}>", decl.type_arity)
        } else {
            String::new()
        };
        let candidate = if arity_count > 1 {
            format!("{}{}({})", decl.base_scope, type_suffix, decl.param_sig)
        } else {
            format!("{}{}", decl.base_scope, type_suffix)
        };
        let occ = seen.entry(candidate.clone()).or_insert(0);
        *occ += 1;
        decl.canonical_scope = if *occ == 1 {
            candidate
        } else {
            format!("{candidate}#{occ}")
        };
    }
    for inv in &mut out.invocations {
        if let Some(idx) = inv.caller_decl_idx {
            if let Some(decl) = out.decls.get(idx) {
                inv.caller_scope = Some(decl.canonical_scope.clone());
            }
        }
    }
}

impl WalkCtx<'_> {
    pub(super) fn walk_type_decl(&mut self, node: Node<'_>) {
        let Some(name_node) = node.child_by_field_name("name") else { return; };
        let name = clean_ident(&self.source[name_node.byte_range()]);
        if name.is_empty() { return; }
        self.types.push(name);
        self.out.type_decls.push((self.current_namespace(), self.current_type().unwrap_or_default()));
        let prev_block = self.push_block();
        self.walk_children(node);
        self.block_id = prev_block;
        self.types.pop();
    }

    pub(super) fn walk_callable(&mut self, node: Node<'_>) {
        let Some(name_node) = node.child_by_field_name("name") else { return; };
        let name = clean_ident(&self.source[name_node.byte_range()]);
        if name.is_empty() { return; }
        let is_ctor = node.kind() == "constructor_declaration";
        let scope = self.canonical_scope(if is_ctor { ".ctor" } else { &name });
        if node.kind() == "local_function_statement" {
            self.out.locals.push(CSharpLocalBinding {
                block_id: self.block_id,
                name: name.clone(),
                kind: CSharpLocalKind::LocalFn { canonical_scope: scope.clone() },
                declared_at: node.start_byte(),
                is_member: false,
            });
        }
        let decl_idx = self.out.decls.len();
        self.out.decls.push(CSharpCallableDecl {
            namespace: self.current_namespace(),
            owner_type: self.caller_scope.is_none().then(|| self.current_type()).flatten(),
            name,
            base_scope: scope.clone(),
            canonical_scope: scope.clone(),
            type_arity: callable_type_arity(node),
            param_sig: parameter_signature(node, self.source),
            is_ctor,
        });
        let (prev_caller, prev_idx, prev_block) = (
            self.caller_scope.replace(scope),
            self.caller_decl_idx.replace(decl_idx),
            self.push_block(),
        );
        record_parameters(node, self.source, self.block_id, &mut self.out.locals);
        self.walk_children(node);
        (self.block_id, self.caller_scope, self.caller_decl_idx) = (prev_block, prev_caller, prev_idx);
    }

    pub(super) fn record_invocation(&mut self, node: Node<'_>) {
        let Some(func) = node.child_by_field_name("function") else { return; };
        let mut source_callee = self.source[func.byte_range()].trim().to_string();
        let (kind, type_arity) = match func.kind() {
            "identifier" | "generic_name" => (
                callable_ident_name(func, self.source)
                    .map_or(CSharpCallKind::Unknown, |name| CSharpCallKind::Bare { name }),
                callable_type_arity(func),
            ),
            "member_access_expression" => extract_member_call(func, self.source),
            "conditional_access_expression" => extract_conditional_call(func, self.source),
            "member_binding_expression" => {
                if let Some(parent) = node.parent().filter(|p| p.kind() == "conditional_access_expression") {
                    source_callee = self.source[parent.start_byte()..func.end_byte()].trim().to_string();
                    extract_member_binding_call(parent, func, self.source)
                } else {
                    (CSharpCallKind::Unknown, 0)
                }
            }
            _ => (CSharpCallKind::Unknown, 0),
        };
        self.push_invocation(node, source_callee, InvocationKind::Call, type_arity, kind);
    }

    pub(super) fn record_object_creation(&mut self, node: Node<'_>) {
        let type_name = node.child_by_field_name("type").and_then(|ty| qualified_type_name(ty, self.source));
        let (source_callee, kind) = match type_name {
            Some(type_name) => (type_name.clone(), CSharpCallKind::Construct { type_name }),
            None => (self.source[node.byte_range()].trim().to_string(), CSharpCallKind::Unknown),
        };
        self.push_invocation(node, source_callee, InvocationKind::Construct, 0, kind);
    }

    fn push_invocation(
        &mut self,
        node: Node<'_>,
        source_callee: String,
        invocation_kind: InvocationKind,
        type_arity: usize,
        kind: CSharpCallKind,
    ) {
        self.out.invocations.push(CSharpInvocation {
            start_byte: node.start_byte(),
            end_byte: node.end_byte(),
            line: node.start_position().row as u32 + 1,
            namespace: self.current_namespace(),
            owner_type: self.current_type(),
            caller_scope: self.caller_scope.clone(),
            caller_decl_idx: self.caller_decl_idx,
            block_id: self.block_id,
            source_callee,
            invocation_kind,
            type_arity,
            kind,
            in_error_node: node_in_syntax_error(node),
        });
    }
}

fn extract_member_call(func: Node<'_>, source: &str) -> (CSharpCallKind, usize) {
    let (Some(name_node), Some(expr)) = (func.child_by_field_name("name"), func.child_by_field_name("expression")) else {
        return (CSharpCallKind::Unknown, 0);
    };
    let Some(member) = callable_ident_name(name_node, source) else {
        return (CSharpCallKind::Unknown, 0);
    };
    let (receiver_chain, receiver_created_type, is_this) = extract_receiver(expr, source);
    (CSharpCallKind::Member { receiver_chain, receiver_created_type, is_this, member }, callable_type_arity(name_node))
}

fn extract_conditional_call(func: Node<'_>, source: &str) -> (CSharpCallKind, usize) {
    let mut cursor = func.walk();
    let res = func.named_children(&mut cursor)
        .find(|c| c.kind() == "member_binding_expression")
        .map_or((CSharpCallKind::Unknown, 0), |b| extract_member_binding_call(func, b, source));
    res
}

fn extract_member_binding_call(cond_access: Node<'_>, binding: Node<'_>, source: &str) -> (CSharpCallKind, usize) {
    let (Some(cond), Some(name_node)) = (cond_access.child_by_field_name("condition"), binding.child_by_field_name("name")) else {
        return (CSharpCallKind::Unknown, 0);
    };
    let Some(member) = callable_ident_name(name_node, source) else {
        return (CSharpCallKind::Unknown, 0);
    };
    let (receiver_chain, receiver_created_type, is_this) = extract_receiver(cond, source);
    (CSharpCallKind::Member { receiver_chain, receiver_created_type, is_this, member }, callable_type_arity(name_node))
}
