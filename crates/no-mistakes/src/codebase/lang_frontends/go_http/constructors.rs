use super::env::{string_literal, RouterState};
use std::collections::HashMap;
use tree_sitter::Node;

pub(super) fn is_router(func: Node<'_>, source: &str) -> bool {
    let Some((pkg, method)) = source[func.byte_range()].split_once('.') else {
        return false;
    };
    if !matches!(
        method,
        "New" | "Default" | "NewMux" | "NewRouter" | "NewServeMux"
    ) {
        return false;
    }
    matches_import(root(func), source, |node, path| {
        constructor_matches(node, source, path, pkg, method)
    })
}

// With creates an inline router sharing the original mux's route tree.
pub(super) fn inline_base<'a>(mut expr: Node<'a>, source: &str) -> Option<Node<'a>> {
    let mut inline = false;
    loop {
        match expr.kind() {
            "parenthesized_expression" => expr = super::env::first_expression(expr)?,
            "call_expression" => {
                let func = expr.child_by_field_name("function")?;
                if &source[func.child_by_field_name("field")?.byte_range()] != "With" {
                    break;
                }
                inline = true;
                expr = func.child_by_field_name("operand")?;
            }
            _ => break,
        }
    }
    (inline && imports_chi(expr, source)).then_some(expr)
}

pub(super) fn router_owner<'a>(
    expr: Node<'_>,
    source: &'a str,
    env: &'a HashMap<String, RouterState>,
) -> Option<&'a str> {
    let expr = inline_base(expr, source).unwrap_or(expr);
    if expr.kind() != "identifier" {
        return None;
    }
    let name = &source[expr.byte_range()];
    match env.get(name) {
        Some(RouterState::Inline(owner)) => Some(owner),
        _ => Some(name),
    }
}

pub(super) fn imports_chi(expr: Node<'_>, source: &str) -> bool {
    matches_import(root(expr), source, |_, path| {
        matches!(path, "github.com/go-chi/chi" | "github.com/go-chi/chi/v5")
    })
}

fn framework_default_alias(path: &str) -> Option<&'static str> {
    match path {
        "github.com/go-chi/chi" | "github.com/go-chi/chi/v5" => Some("chi"),
        "github.com/gorilla/mux" => Some("mux"),
        "github.com/gin-gonic/gin" => Some("gin"),
        "github.com/labstack/echo" | "github.com/labstack/echo/v4" => Some("echo"),
        "github.com/gofiber/fiber/v2" | "github.com/gofiber/fiber/v3" => Some("fiber"),
        _ => None,
    }
}

pub(super) fn imports_router_framework(expr: Node<'_>, source: &str) -> bool {
    matches_import(root(expr), source, |_, path| {
        framework_default_alias(path).is_some()
    })
}

pub(super) fn is_router_framework_alias(expr: Node<'_>, source: &str, pkg: &str) -> bool {
    matches_import(root(expr), source, |node, path| {
        let Some(default) = framework_default_alias(path) else {
            return false;
        };
        node.child_by_field_name("name")
            .map_or(default, |n| &source[n.byte_range()])
            == pkg
    })
}

pub(super) fn imports_net_http(expr: Node<'_>, source: &str) -> bool {
    matches_import(root(expr), source, |_, path| path == "net/http")
}

pub(super) fn is_net_http_alias(expr: Node<'_>, source: &str, pkg: &str) -> bool {
    matches_import(root(expr), source, |node, path| {
        path == "net/http"
            && node
                .child_by_field_name("name")
                .map_or("http", |n| &source[n.byte_range()])
                == pkg
    })
}

fn root(mut root: Node<'_>) -> Node<'_> {
    while let Some(parent) = root.parent() {
        root = parent;
    }
    root
}

fn matches_import(
    node: Node<'_>,
    source: &str,
    accept: impl Fn(Node<'_>, &str) -> bool + Copy,
) -> bool {
    if node.kind() != "import_spec" {
        return node.named_children(&mut node.walk()).any(|child| {
            matches!(
                child.kind(),
                "import_declaration" | "import_spec_list" | "import_spec"
            ) && matches_import(child, source, accept)
        });
    }
    let Some(path) = node
        .child_by_field_name("path")
        .and_then(|n| string_literal(n, source))
    else {
        return false;
    };
    accept(node, &path)
}

fn constructor_matches(node: Node<'_>, source: &str, path: &str, pkg: &str, method: &str) -> bool {
    // Each pair identifies a constructor returning the framework's router type.
    let default = match (path, method) {
        ("net/http", "NewServeMux") => "http",
        ("github.com/go-chi/chi" | "github.com/go-chi/chi/v5", "NewRouter" | "NewMux") => "chi",
        ("github.com/gorilla/mux", "NewRouter") => "mux",
        ("github.com/gin-gonic/gin", "New" | "Default") => "gin",
        ("github.com/labstack/echo" | "github.com/labstack/echo/v4", "New") => "echo",
        ("github.com/gofiber/fiber/v2" | "github.com/gofiber/fiber/v3", "New") => "fiber",
        _ => return false,
    };
    node.child_by_field_name("name")
        .map_or(default, |n| &source[n.byte_range()])
        == pkg
}
