use super::parse::WalkCtx;
use super::parse_bindings::extract_type_path;
use super::parse_functions::type_parameters;
use super::parse_path::{clean_ident, parse_visibility_modifier};
use crate::fx::FxHashMap;
use tree_sitter::Node;

impl WalkCtx<'_> {
    pub(super) fn record_container_scope(&mut self, node_id: usize, name: &str) {
        if self.caller_scope.is_none() && !self.in_expr_block {
            let mut parts = self.mod_path.clone();
            parts.push(name.to_string());
            self.decl_scopes.insert(node_id, parts.join("::"));
        }
    }

    pub(super) fn walk_type_item(&mut self, node: Node<'_>) {
        if let Some(name) = node
            .child_by_field_name("name")
            .map(|n| clean_ident(&self.source[n.byte_range()]))
            .filter(|s| !s.is_empty())
        {
            self.record_container_scope(node.id(), &name);
            self.out.types.push((
                self.mod_path.clone(),
                name.clone(),
                parse_visibility_modifier(node, self.source),
            ));
            if node.kind() == "type_item" {
                if let Some(target) = node
                    .child_by_field_name("type")
                    .and_then(|ty| extract_type_path(ty, self.source))
                    .and_then(|mut path| path.segments.pop())
                {
                    self.out.type_aliases.push((name.clone(), target));
                }
            } else if node.kind() == "enum_item" {
                let variants = node
                    .child_by_field_name("body")
                    .map(|body| {
                        let mut cursor = body.walk();
                        body.named_children(&mut cursor)
                            .filter(|child| child.kind() == "enum_variant")
                            .filter_map(|variant| {
                                variant
                                    .child_by_field_name("name")
                                    .map(|n| clean_ident(&self.source[n.byte_range()]))
                                    .filter(|s| !s.is_empty())
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.out.enums.push((self.mod_path.clone(), name, variants));
            }
        }
        self.walk_children(node);
    }

    pub(super) fn walk_trait_item(&mut self, node: Node<'_>) {
        let name = node
            .child_by_field_name("name")
            .map(|n| clean_ident(&self.source[n.byte_range()]))
            .filter(|s| !s.is_empty());
        if let Some(ref ty) = name {
            self.record_container_scope(node.id(), ty);
            self.out.types.push((
                self.mod_path.clone(),
                ty.clone(),
                parse_visibility_modifier(node, self.source),
            ));
        }
        let (prev_ty, prev_inherent, prev_is_trait) = (
            std::mem::replace(&mut self.impl_type, name),
            std::mem::replace(&mut self.impl_type_is_concrete, false),
            std::mem::replace(&mut self.impl_is_trait, true),
        );
        self.walk_children(node);
        (
            self.impl_type,
            self.impl_type_is_concrete,
            self.impl_is_trait,
        ) = (prev_ty, prev_inherent, prev_is_trait);
    }

    pub(super) fn walk_impl_item(&mut self, node: Node<'_>) {
        let path = node
            .child_by_field_name("type")
            .and_then(|t| extract_type_path(t, self.source));
        // In a blanket impl, substituting the parameter name for Self can
        // accidentally select an unrelated item in the enclosing module.
        let concrete = path.as_ref().is_some_and(|ty| {
            ty.absolute || !type_parameters(node, self.source).contains(&ty.segments[0])
        });
        let ty = path.map(|s| s.segments.join("::"));
        if let Some(ref name) = ty {
            self.record_container_scope(node.id(), name);
        }
        let is_trait_impl = node.child_by_field_name("trait").is_some();
        let previous_block = std::mem::replace(&mut self.impl_block, self.block_id);
        let (prev_ty, prev_inherent, prev_is_trait) = (
            std::mem::replace(&mut self.impl_type, ty),
            std::mem::replace(&mut self.impl_type_is_concrete, concrete),
            std::mem::replace(&mut self.impl_is_trait, is_trait_impl),
        );
        self.walk_children(node);
        (
            self.impl_type,
            self.impl_type_is_concrete,
            self.impl_is_trait,
        ) = (prev_ty, prev_inherent, prev_is_trait);
        self.impl_block = previous_block;
    }
}

pub(super) fn rust_node_scope(
    node: Node<'_>,
    decl_scopes: &FxHashMap<usize, String>,
) -> (Option<String>, bool) {
    crate::codebase::lang_frontends::native_syntax_gaps::scoped_decl_node_scope(
        node,
        decl_scopes,
        &[
            "block",
            "declaration_list",
            "field_declaration_list",
            "enum_variant_list",
        ],
        &["use_declaration", "extern_crate_declaration"],
    )
}

pub(super) fn extract_mod_path_attr(node: Node<'_>, source: &str) -> Option<String> {
    let mut prev = node.prev_named_sibling();
    while let Some(sib) = prev {
        match sib.kind() {
            "line_comment" | "block_comment" => prev = sib.prev_named_sibling(),
            "attribute_item" => {
                if let Some(path) = parse_path_attribute(sib, source) {
                    return Some(path);
                }
                prev = sib.prev_named_sibling();
            }
            _ => break,
        }
    }
    None
}

fn parse_path_attribute(attr_item: Node<'_>, source: &str) -> Option<String> {
    let attr = attr_item
        .named_children(&mut attr_item.walk())
        .find(|c| c.kind() == "attribute")?;
    let name = attr.named_child(0)?;
    if source[name.byte_range()].trim() != "path" {
        return None;
    }
    let val = attr
        .child_by_field_name("value")
        .or_else(|| attr.named_child(1))?;
    let raw = source[val.byte_range()].trim();
    raw.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .map(str::to_string)
}

pub(super) fn whole_value_pattern_ident(mut node: Node<'_>, source: &str) -> Option<String> {
    loop {
        match node.kind() {
            "identifier" => {
                let name = clean_ident(&source[node.byte_range()]);
                return (!name.is_empty() && name != "_").then_some(name);
            }
            "mut_pattern" | "ref_pattern" => {
                node = node.named_child(0)?;
            }
            _ => return None,
        }
    }
}

pub(super) fn is_std_expr_macro(name: &str) -> bool {
    matches!(
        name,
        "assert"
            | "assert_eq"
            | "assert_ne"
            | "debug_assert"
            | "debug_assert_eq"
            | "debug_assert_ne"
            | "println"
            | "eprintln"
            | "print"
            | "eprint"
            | "format"
            | "format_args"
            | "write"
            | "writeln"
            | "panic"
            | "todo"
            | "unimplemented"
            | "unreachable"
            | "dbg"
            | "vec"
            | "matches"
    )
}
