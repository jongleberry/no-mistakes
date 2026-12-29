use super::env::string_literal;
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

pub(super) fn imports_chi(expr: Node<'_>, source: &str) -> bool {
    matches_import(root(expr), source, |_, path| {
        matches!(path, "github.com/go-chi/chi" | "github.com/go-chi/chi/v5")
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
