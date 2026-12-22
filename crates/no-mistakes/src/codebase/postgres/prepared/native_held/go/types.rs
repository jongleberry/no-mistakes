//! Go import and type classification for held-client analysis.
use super::super::model::BindingKind;
use super::GoCtx;

pub(super) fn is_pg_pool_import(raw: &str) -> bool {
    if raw == "database/sql" || raw == "github.com/jackc/pgx/pgxpool" {
        return true;
    }
    let Some(rest) = raw.strip_prefix("github.com/jackc/pgx/v") else {
        return false;
    };
    let Some(ver) = rest.strip_suffix("/pgxpool") else {
        return false;
    };
    !ver.is_empty() && ver.bytes().all(|b| b.is_ascii_digit())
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
        if ctx.imports.get(pkg).is_some_and(|p| is_go_non_pool_pkg(p)) {
            return BindingKind::NonPool;
        }
        return BindingKind::Unknown;
    }
    if ctx.concrete_structs.contains(trimmed) {
        return BindingKind::NonPool;
    }
    BindingKind::Unknown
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
