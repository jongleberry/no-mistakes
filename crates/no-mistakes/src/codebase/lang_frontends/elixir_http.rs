#[path = "elixir_http_ast.rs"]
mod ast;

use std::cell::RefCell;
use tree_sitter::{Node, Parser, Tree};

thread_local! {
    static ELIXIR_PARSER: RefCell<Parser> = RefCell::new(new_elixir_parser());
}

pub(super) fn new_elixir_parser() -> Parser {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_elixir::LANGUAGE.into())
        .expect("tree-sitter-elixir grammar");
    parser
}

pub(super) fn routes_and_clients(
    source: &str,
    stripped: &str,
    skip_routes: bool,
) -> (Vec<(String, String)>, Vec<String>) {
    let routes = if skip_routes {
        Vec::new()
    } else {
        extract_http_routes(source)
    };
    (routes, super::super::http_clients::extract_elixir(stripped))
}

pub(super) fn extract_http_routes(source: &str) -> Vec<(String, String)> {
    let Some(tree) = parse_elixir(source) else {
        return Vec::new();
    };
    let mut walker = Walker {
        source,
        prefixes: Vec::new(),
        routes: Vec::new(),
    };
    walker.walk(tree.root_node());
    walker.routes.sort();
    walker.routes.dedup();
    walker.routes
}

fn parse_elixir(source: &str) -> Option<Tree> {
    ELIXIR_PARSER.with(|parser| parser.borrow_mut().parse(source, None))
}

struct Walker<'a> {
    source: &'a str,
    prefixes: Vec<Option<String>>,
    routes: Vec<(String, String)>,
}

impl<'a> Walker<'a> {
    fn walk(&mut self, node: Node<'_>) {
        match node.kind() {
            "string" | "charlist" | "sigil" | "comment" => {}
            "call" => self.visit_call(node),
            _ => self.walk_children(node),
        }
    }

    fn walk_children(&mut self, node: Node<'_>) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.walk(child);
        }
    }

    fn visit_call(&mut self, node: Node<'_>) {
        match ast::call_target_name(node, self.source) {
            Some("def" | "defp" | "defmacro" | "defmacrop") => {
                if let Some(body) = ast::child_of_kind(node, "do_block") {
                    self.walk_do_block(node.start_position().column, body);
                } else if let Some(body) = ast::keyword_body(node, self.source) {
                    self.walk(body);
                }
            }
            Some("scope") => self.visit_scope(node),
            Some("resources") => self.visit_resources(node),
            Some("get" | "post" | "put" | "patch" | "delete") => self.visit_verb(node),
            _ => self.walk_children(node),
        }
    }

    fn visit_scope(&mut self, node: Node<'_>) {
        let Some(block) = ast::child_of_kind(node, "do_block") else {
            return;
        };
        let prefix = ast::first_arg_string(node, self.source);
        self.prefixes.push(prefix);
        self.walk_do_block(node.start_position().column, block);
        self.prefixes.pop();
    }

    fn walk_do_block(&mut self, call_col: usize, block: Node<'_>) {
        let unclosed = ast::is_unclosed_do_block(block);
        let mut cursor = block.walk();
        for child in block
            .named_children(&mut cursor)
            .filter(|node| !node.is_extra())
        {
            if unclosed && child.start_position().column <= call_col {
                break;
            }
            self.walk(child);
        }
    }

    fn visit_resources(&mut self, node: Node<'_>) {
        if node.has_error()
            || node.next_sibling().is_some_and(|next| {
                next.is_error() && next.start_position().row == node.end_position().row
            })
            || ast::child_of_kind(node, "do_block").is_some()
            || self.has_opaque_prefix()
        {
            return;
        }
        let Some((path, controller)) = ast::bare_resources_args(node, self.source) else {
            return;
        };
        for (action_path, handler) in ast::expand_resources(&path, &controller) {
            self.routes.push((self.join_path(&action_path), handler));
        }
    }

    fn visit_verb(&mut self, node: Node<'_>) {
        if ast::child_of_kind(node, "do_block").is_some() || self.has_opaque_prefix() {
            return;
        }
        let Some((path, controller, action)) = ast::verb_args(node, self.source) else {
            return;
        };
        self.routes
            .push((self.join_path(&path), format!("{controller}.{action}")));
    }

    fn has_opaque_prefix(&self) -> bool {
        self.prefixes.iter().any(Option::is_none)
    }

    fn join_path(&self, path: &str) -> String {
        let prefix = self
            .prefixes
            .iter()
            .filter_map(Option::as_deref)
            .fold(None, |acc, part| {
                Some(super::super::http_routes::join_route(acc.as_deref(), part))
            });
        super::super::http_routes::join_route(prefix.as_deref(), path)
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "elixir_http_tests.rs"]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "elixir_http_nested_resources_tests.rs"]
mod nested_resources_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "elixir_http_recovery_tests.rs"]
mod recovery_tests;
