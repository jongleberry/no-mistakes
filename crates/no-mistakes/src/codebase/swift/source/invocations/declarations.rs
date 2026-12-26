use super::parse::WalkCtx;
use super::parse_helpers::{clean_ident, extract_type_name, record_parameters};
use super::signature::{parameters, signature};
use super::types::{Dispatch, SwiftCallableDecl, SwiftLocalBinding, SwiftLocalKind};
use crate::fx::{fx_map, FxHashSet};
use tree_sitter::Node;

fn name(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "init_declaration" => Some("init".into()),
        "function_declaration" => node
            .child_by_field_name("name")
            .map(|n| clean_ident(&source[n.byte_range()]))
            .filter(|name| !name.is_empty()),
        _ => None,
    }
}

fn modifier(node: Node<'_>, source: &str, wanted: &str) -> bool {
    node.named_child(0)
        .filter(|n| n.kind() == "modifiers")
        .is_some_and(|n| {
            source[n.byte_range()]
                .split_whitespace()
                .any(|m| m == wanted)
        })
}

// File + scope is already unique across files. Preserve existing selectors
// except where multiple declarations in this file would share a graph node.
pub(super) fn overloads(
    root: Node<'_>,
    source: &str,
    extensions: &crate::fx::FxHashMap<usize, String>,
) -> FxHashSet<usize> {
    let mut first = fx_map();
    let mut overloaded = crate::fx::fx_set();
    let mut bodies = vec![(root, String::new())];
    while let Some((body, owner)) = bodies.pop() {
        let mut cursor = body.walk();
        for node in body.named_children(&mut cursor) {
            if let Some(name) = name(node, source) {
                if let Some(previous) = first.insert((owner.clone(), name), node.id()) {
                    overloaded.extend([previous, node.id()]);
                }
            } else if node.kind() == "class_declaration" {
                if let (Some(ty), Some(body)) = (
                    node.child_by_field_name("name"),
                    node.child_by_field_name("body"),
                ) {
                    let ty = extensions
                        .get(&node.id())
                        .map_or(&source[ty.byte_range()], String::as_str);
                    bodies.push((body, format!("{owner}.{ty}")));
                }
            }
        }
    }
    overloaded
}

impl WalkCtx<'_> {
    pub(super) fn walk_type_decl(&mut self, node: Node<'_>) {
        let Some(name) = node
            .child_by_field_name("name")
            .and_then(|n| extract_type_name(n, self.source))
        else {
            return;
        };
        self.types
            .push(self.extension_names.remove(&node.id()).unwrap_or(name));
        let ty = self.types.join(".");
        if self.caller_scope.is_none() {
            self.decl_scopes.insert(node.id(), ty.clone());
        }
        let kind = node
            .child_by_field_name("declaration_kind")
            .map(|n| n.kind());
        if kind != Some("extension") {
            let dispatch = if node.kind() == "protocol_declaration" {
                protocol_dispatch(node, self.source, &ty)
            } else if modifier(node, self.source, "@objcMembers") {
                Dispatch::Dynamic
            } else if kind == Some("class") && !modifier(node, self.source, "final") {
                Dispatch::Class
            } else {
                Dispatch::Fixed
            };
            self.out.type_decls.push((ty.clone(), dispatch));
        }
        let prev_block = self.push_block();
        self.out.type_blocks.insert(self.block_id, ty);
        self.walk_children(node);
        self.block_id = prev_block;
        self.types.pop();
    }

    pub(super) fn walk_callable(&mut self, node: Node<'_>) {
        let Some(name) = name(node, self.source) else {
            self.walk_children(node);
            return;
        };
        let is_init = node.kind() == "init_declaration";
        let is_local_fn = (self.caller_scope.is_some() || self.in_expr_block) && !is_init;
        let base = self.canonical_scope(&name, is_local_fn);
        let params = parameters(node, self.source);
        let private = modifier(node, self.source, "private");
        let is_static = modifier(node, self.source, "static");
        let type_method = is_static
            || modifier(node, self.source, "class")
            || node.child(0).is_some_and(|n| n.kind() == "class");
        let scope = if self.overloaded.contains(&node.id()) {
            let labeled = signature(&base, &params);
            if type_method {
                format!("{labeled}#static")
            } else {
                labeled
            }
        } else {
            base.clone()
        };
        // Labels and static membership alone cannot distinguish type-only
        // overloads. Count occurrences before walking their bodies so an
        // exact incoming edge can never inherit another overload's calls.
        let scope = super::parse_helpers::unique_scope(scope, &mut self.scope_counts);
        self.decl_scopes.insert(node.id(), scope.clone());
        if is_local_fn {
            self.out.locals.push(SwiftLocalBinding {
                block_id: self.block_id,
                name: name.clone(),
                kind: SwiftLocalKind::LocalFn {
                    canonical_scope: scope.clone(),
                },
                declared_at: node.start_byte(),
                is_member: false,
            });
        }
        self.out.decls.push(SwiftCallableDecl {
            owner_type: (!is_local_fn).then(|| self.current_type()).flatten(),
            base,
            params,
            extension_member: node
                .parent()
                .and_then(|body| body.parent())
                .and_then(|decl| decl.child_by_field_name("declaration_kind"))
                .is_some_and(|kind| kind.kind() == "extension"),
            private: super::parse_helpers::file_only(node, self.source),
            dynamic: modifier(node, self.source, "dynamic") || modifier(node, self.source, "@objc"),
            fixed: is_init || is_static || private || modifier(node, self.source, "final"),
            is_static: type_method,
            block_id: self.block_id,
            canonical_scope: scope.clone(),
        });
        let previous = self.static_context;
        if !is_local_fn {
            self.static_context = Some(type_method);
        }
        let (prev_caller, prev_block) = (self.caller_scope.replace(scope), self.push_block());
        record_parameters(node, self.source, self.block_id, &mut self.out.locals);
        self.walk_children(node);
        self.static_context = previous;
        (self.block_id, self.caller_scope) = (prev_block, prev_caller);
    }
}

// An extension-only member has direct dispatch. A default implementation of a
// requirement can instead be replaced by the conforming type's witness.
fn protocol_dispatch(node: Node<'_>, source: &str, ty: &str) -> Dispatch {
    let mut cursor = node.walk();
    if node.has_error()
        || node
            .named_children(&mut cursor)
            .any(|n| n.kind() == "inheritance_specifier")
    {
        // The parent protocol can introduce additional requirements.
        return Dispatch::Dynamic;
    }
    let Some(body) = node.child_by_field_name("body") else {
        return Dispatch::Dynamic;
    };
    let mut requirements = crate::fx::fx_set();
    for member in body.named_children(&mut cursor) {
        let name = match member.kind() {
            "protocol_function_declaration" => {
                let Some(name) = member.child_by_field_name("name") else {
                    return Dispatch::Dynamic;
                };
                clean_ident(&source[name.byte_range()])
            }
            "init_declaration" => "init".into(),
            _ => continue,
        };
        requirements.insert(signature(
            &format!("{ty}.{name}"),
            &parameters(member, source),
        ));
    }
    Dispatch::Protocol(requirements)
}
