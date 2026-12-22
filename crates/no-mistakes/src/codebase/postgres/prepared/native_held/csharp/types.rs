//! C# type and constructor classification for held-client analysis.
use super::super::model::BindingKind;
use super::CsCtx;
use tree_sitter::Node;

pub(super) fn classify_type(ty: &str, ctx: &CsCtx<'_>) -> BindingKind {
    let base = unwrap_nullable(ty.trim());
    if base.is_empty() {
        return BindingKind::Unknown;
    }
    if is_pool_type(base, ctx) {
        return BindingKind::Pool;
    }
    if base.ends_with("[]")
        || base.starts_with('(')
        || is_cs_builtin(base)
        || is_known_non_pool_type(base, ctx)
    {
        return BindingKind::NonPool;
    }
    BindingKind::Unknown
}

pub(super) fn is_pool_type(base: &str, ctx: &CsCtx<'_>) -> bool {
    let base = unwrap_nullable(base.trim());
    base == "Npgsql.NpgsqlDataSource"
        || base == "System.Data.Common.DbDataSource"
        || (ctx.usings.contains("Npgsql") && matches!(base, "NpgsqlDataSource" | "DbDataSource"))
        || (ctx.usings.contains("System.Data.Common") && base == "DbDataSource")
}

pub(super) fn is_pool_builder_ctor(node: Node<'_>, ctx: &CsCtx<'_>) -> Option<&'static str> {
    if node.kind() != "object_creation_expression" {
        return None;
    }
    let ty = node
        .child_by_field_name("type")
        .map(|t| ctx.text(t).trim())?;
    if ty == "Npgsql.NpgsqlDataSourceBuilder" {
        Some("Npgsql.NpgsqlDataSourceBuilder")
    } else if ty == "NpgsqlDataSourceBuilder" && ctx.usings.contains("Npgsql") {
        Some("NpgsqlDataSourceBuilder")
    } else {
        None
    }
}

pub(super) fn object_creation_kind(node: Node<'_>, ctx: &CsCtx<'_>) -> BindingKind {
    if node.kind() != "object_creation_expression" {
        return BindingKind::Unknown;
    }
    let Some(ty) = node.child_by_field_name("type").map(|t| ctx.text(t).trim()) else {
        return BindingKind::Unknown;
    };
    if matches!(ty, "object" | "System.Object") {
        return BindingKind::NonPool;
    }
    classify_type(ty, ctx)
}

fn unwrap_nullable(mut ty: &str) -> &str {
    loop {
        if let Some(inner) = ty.strip_suffix('?') {
            ty = inner.trim();
        } else if let Some(inner) = ty
            .strip_prefix("Nullable<")
            .or_else(|| ty.strip_prefix("System.Nullable<"))
            .and_then(|s| s.strip_suffix('>'))
        {
            ty = inner.trim();
        } else {
            return ty;
        }
    }
}

fn is_cs_builtin(ty: &str) -> bool {
    matches!(
        ty,
        "bool"
            | "byte"
            | "sbyte"
            | "char"
            | "decimal"
            | "double"
            | "float"
            | "int"
            | "uint"
            | "nint"
            | "nuint"
            | "long"
            | "ulong"
            | "short"
            | "ushort"
            | "string"
            | "void"
    )
}

fn is_known_non_pool_type(ty: &str, ctx: &CsCtx<'_>) -> bool {
    let head = ty.split('<').next().unwrap_or(ty).trim();
    if head == "Npgsql.NpgsqlConnection"
        || (head == "NpgsqlConnection" && ctx.usings.contains("Npgsql"))
    {
        return true;
    }
    let (ns, short) = match head.rsplit_once('.') {
        Some((ns, short)) => (Some(ns), short),
        None => (None, head),
    };
    let matches_ns =
        |expected: &str| ns == Some(expected) || (ns.is_none() && ctx.usings.contains(expected));
    match short {
        "String" | "Int32" | "Int64" | "Boolean" | "Guid" | "DateTime" | "TimeSpan" | "Uri" => {
            matches_ns("System")
        }
        "CancellationToken" | "SemaphoreSlim" | "Mutex" | "ReaderWriterLockSlim" => {
            matches_ns("System.Threading")
        }
        "HttpClient" => matches_ns("System.Net.Http"),
        "Stream" | "MemoryStream" | "FileStream" => matches_ns("System.IO"),
        "List" | "Dictionary" | "HashSet" | "Queue" | "Stack" => {
            matches_ns("System.Collections.Generic")
        }
        _ => false,
    }
}
