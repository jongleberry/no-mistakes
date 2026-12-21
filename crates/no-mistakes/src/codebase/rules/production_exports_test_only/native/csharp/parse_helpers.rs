use super::parse::{CSharpVis, ParsedCSharpFile};
use tree_sitter::{Node, Tree};

pub(super) fn parse_tree(source: &str) -> Tree {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("compatible C# grammar");
    parser
        .parse(source, None)
        .expect("tree-sitter-c-sharp produces tree")
}

pub(super) fn record_using(node: Node<'_>, src: &str, out: &mut ParsedCSharpFile) {
    let raw = text(node, src);
    let is_global = has_token(node, "global");
    let is_static = has_token(node, "static");
    let target = raw
        .trim_end_matches(';')
        .trim_start_matches("global")
        .trim()
        .trim_start_matches("using")
        .trim()
        .trim_start_matches("static")
        .trim();
    if let Some((alias, rhs)) = target.split_once('=') {
        let alias = clean_ident(alias.trim());
        let rhs = strip_generics(rhs.trim().trim_start_matches("global::"));
        if !alias.is_empty() && !rhs.is_empty() {
            out.aliases.push((alias, rhs, is_global));
        }
    } else if is_static {
        let rhs = strip_generics(target.trim_start_matches("global::"));
        if !rhs.is_empty() {
            out.static_usings.push(rhs);
        }
    } else {
        let ns = target.trim_start_matches("global::").to_owned();
        if !ns.is_empty() {
            out.usings.push((ns, is_global));
        }
    }
}

pub(super) fn record_assembly_attr(node: Node<'_>, src: &str, out: &mut ParsedCSharpFile) {
    let raw = text(node, src);
    if !raw.contains("InternalsVisibleTo") {
        return;
    }
    if let Some(start) = raw.find('"') {
        if let Some(end) = raw[start + 1..].find('"') {
            let asm = raw[start + 1..start + 1 + end]
                .split(',')
                .next()
                .unwrap_or("")
                .trim();
            if !asm.is_empty() {
                out.internals_visible_to.push(asm.to_owned());
            }
        }
    }
}

pub(super) fn extract_vis(node: Node<'_>, src: &str) -> Option<CSharpVis> {
    let mut cursor = node.walk();
    let mut vis = CSharpVis::Internal;
    for child in node.children(&mut cursor) {
        if child.kind() != "modifier" {
            continue;
        }
        match text(child, src) {
            "public" => vis = CSharpVis::Public,
            "private" | "file" => return None,
            "internal" => vis = CSharpVis::Internal,
            _ => {}
        }
    }
    Some(vis)
}

pub(super) fn is_entrypoint_type(node: Node<'_>, src: &str) -> bool {
    let raw = text(node, src);
    raw.contains("[ApiController")
        || raw.contains(": ControllerBase")
        || raw.contains(": Controller")
        || has_static_main(node, src)
}

fn has_static_main(node: Node<'_>, src: &str) -> bool {
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        if cur.kind() == "method_declaration" {
            let name = cur.child_by_field_name("name").map(|n| clean_ident(text(n, src)));
            if name.as_deref() == Some("Main") && has_modifier(cur, src, "static") {
                return true;
            }
        }
        let mut cursor = cur.walk();
        stack.extend(cur.named_children(&mut cursor));
    }
    false
}

fn has_modifier(node: Node<'_>, src: &str, want: &str) -> bool {
    let mut cursor = node.walk();
    let found = node
        .children(&mut cursor)
        .any(|c| c.kind() == "modifier" && text(c, src) == want);
    found
}

fn has_token(node: Node<'_>, want: &str) -> bool {
    let mut cursor = node.walk();
    let found = node.children(&mut cursor).any(|c| c.kind() == want);
    found
}

pub(super) fn text<'a>(node: Node<'_>, src: &'a str) -> &'a str {
    &src[node.byte_range()]
}

pub(super) fn clean_ident(raw: &str) -> String {
    raw.trim().trim_start_matches('@').to_owned()
}

pub(super) fn strip_generics(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut depth = 0usize;
    for ch in raw.chars() {
        match ch {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            _ if depth == 0 && !ch.is_whitespace() => out.push(ch),
            _ => {}
        }
    }
    out
}
