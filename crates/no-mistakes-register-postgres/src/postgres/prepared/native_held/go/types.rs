//! Go import and type classification for held-client analysis.
use super::super::model::BindingKind;
use super::paths::default_go_pkg_name;
use super::GoCtx;
use tree_sitter::Node;

pub(super) fn collect_imports(root: Node<'_>, ctx: &mut GoCtx<'_>) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "import_spec" {
            if let Some(path_node) = node.child_by_field_name("path") {
                let raw = ctx.text(path_node).trim_matches('"').trim_matches('`');
                let alias = node
                    .child_by_field_name("name")
                    .map(|n| ctx.text(n).to_owned())
                    .unwrap_or_else(|| default_go_pkg_name(raw).to_owned());
                if is_pg_pool_import(raw) {
                    ctx.pool_pkgs.push(alias.clone());
                }
                ctx.uses_driver |= is_driver(raw);
                ctx.imports.insert(alias, raw.to_owned());
            }
            continue;
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            stack.push(child);
        }
    }
}

/// Drivers for PostgreSQL, and the packages that wrap `database/sql`.
pub(super) fn is_driver(path: &str) -> bool {
    [
        "database/sql",
        "github.com/jackc/pgx",
        "github.com/jackc/pgconn",
        "github.com/jmoiron/sqlx",
        "github.com/lib/pq",
    ]
    .iter()
    .filter_map(|module| path.strip_prefix(module))
    .any(|rest| rest.is_empty() || rest.starts_with('/'))
}

fn is_pg_pool_import(raw: &str) -> bool {
    raw == "database/sql" || raw.strip_suffix("/pgxpool").is_some_and(is_pgx)
}

// An embedded transaction promotes methods on an already checked-out
// connection. Other embeddings might promote methods from a pool.
pub(super) fn is_transaction(ty: &str, ctx: &GoCtx<'_>) -> bool {
    ty.trim_start_matches('*')
        .strip_suffix(".Tx")
        .and_then(|pkg| ctx.imports.get(pkg))
        .is_some_and(|path| path == "database/sql" || is_pgx(path))
}

fn is_pgx(path: &str) -> bool {
    path == "github.com/jackc/pgx"
        || path
            .strip_prefix("github.com/jackc/pgx/v")
            .is_some_and(|version| {
                !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit())
            })
}

pub(super) fn is_acquire_method(method: &str) -> bool {
    matches!(method, "Acquire" | "Conn" | "Begin" | "BeginTx")
}

pub(super) fn is_query_method(method: &str) -> bool {
    matches!(
        method,
        "Query"
            | "QueryRow"
            | "Exec"
            | "SendBatch"
            | "ExecContext"
            | "QueryContext"
            | "QueryRowContext"
    )
}

pub(super) fn is_release_method(method: &str) -> bool {
    matches!(method, "Release" | "Close" | "Commit" | "Rollback")
}

pub(super) fn is_go_non_pool_pkg(path: &str) -> bool {
    matches!(
        path,
        "sync"
            | "sync/atomic"
            | "context"
            | "time"
            | "bytes"
            | "strings"
            | "io"
            | "os"
            | "net/http"
            | "fmt"
            | "log"
            | "encoding/json"
            | "regexp"
            | "bufio"
    ) || path.starts_with("golang.org/x/sync/")
}

pub(super) fn classify_type(ty: &str, ctx: &GoCtx<'_>) -> BindingKind {
    let trimmed = ty.trim().trim_start_matches('*').trim();
    if trimmed.is_empty() {
        return BindingKind::Unknown;
    }
    if is_go_composite_non_pool(trimmed) || is_go_builtin(trimmed) {
        return BindingKind::NonPool;
    }
    let trimmed = without_type_args(trimmed);
    if let Some((pkg, name)) = trimmed.split_once('.') {
        if ctx.pool_pkgs.iter().any(|p| p == pkg) {
            let is_sql = ctx.imports.get(pkg).is_some_and(|p| p == "database/sql");
            let is_pool = if is_sql { name == "DB" } else { name == "Pool" };
            return if is_pool {
                BindingKind::Pool
            } else {
                BindingKind::NonPool
            };
        }
        // A transaction already owns its connection. Conn returns it and Begin
        // creates a savepoint, so neither call acquires from a pool.
        if ctx
            .imports
            .get(pkg)
            .is_some_and(|path| is_go_non_pool_pkg(path) || (name == "Tx" && is_pgx(path)))
        {
            return BindingKind::NonPool;
        }
        return BindingKind::Unknown;
    }
    if ctx.concrete_structs.contains(trimmed) {
        return BindingKind::NonPool;
    }
    BindingKind::Unknown
}

/// `Repo` in `Repo[T]`.
pub(super) fn without_type_args(ty: &str) -> &str {
    ty.split_once('[').map_or(ty, |(name, _)| name)
}

fn is_go_composite_non_pool(ty: &str) -> bool {
    ty.starts_with("[]")
        || ty.starts_with('[')
        || ty.starts_with("map[")
        || ty.starts_with("chan ")
        || ty.starts_with("<-chan ")
        || ty.starts_with("chan<- ")
        || ty.starts_with("func(")
}

fn is_go_builtin(ty: &str) -> bool {
    matches!(
        ty,
        "bool"
            | "string"
            | "byte"
            | "rune"
            | "int"
            | "int8"
            | "int16"
            | "int32"
            | "int64"
            | "uint"
            | "uint8"
            | "uint16"
            | "uint32"
            | "uint64"
            | "uintptr"
            | "float32"
            | "float64"
            | "complex64"
            | "complex128"
            | "error"
    )
}
