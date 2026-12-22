//! Cross-file wrapper summary types for `gh-api-argument-safety`.

use oxc_ast::ast::Program;
use std::collections::{BTreeMap, BTreeSet};

#[path = "summary_extract.rs"]
pub(super) mod extract;
#[path = "summary_extract_calls.rs"]
pub(super) mod extract_calls;
#[path = "summary_resolve.rs"]
pub(super) mod resolve;

pub(super) use resolve::WrapperResolver;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WrapperSpec {
    pub(super) program_index: Option<usize>,
    pub(super) argv_index: usize,
    pub(super) includes_api: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ResolvedCallee {
    Promisify,
    Spec(WrapperSpec),
}

#[derive(Debug, Clone)]
pub(super) enum LocalExpr {
    Ident(String),
    Member(Box<LocalExpr>, String),
    PromisifyCall {
        wrapper: Box<LocalExpr>,
        inner: Box<LocalExpr>,
    },
    Import {
        source: String,
        export: String,
    },
    Namespace(String),
    Forward(ForwardSpec),
}

#[derive(Debug, Clone)]
pub(super) struct ForwardSpec {
    pub(super) callee: Box<LocalExpr>,
    pub(super) body_call_offset: u32,
    pub(super) program_arg: ForwardProgram,
    pub(super) argv_param_index: usize,
    pub(super) prepends_api: bool,
}

#[derive(Debug, Clone)]
pub(super) enum ForwardProgram {
    FixedGh,
    Param(usize),
}

#[derive(Debug, Clone)]
pub(super) enum ExportEntry {
    Local(LocalExpr),
    Reexport { source: String, export: String },
}

#[derive(Debug, Default)]
pub(super) struct FileSummary {
    pub(super) locals: BTreeMap<String, LocalExpr>,
    pub(super) exports: BTreeMap<String, ExportEntry>,
    pub(super) star_reexports: Vec<String>,
    pub(super) forwarded_body_offsets: BTreeSet<u32>,
    pub(super) reassigned: BTreeSet<String>,
}

impl FileSummary {
    pub(super) fn from_program(program: &Program<'_>) -> Self {
        extract::extract_summary(program)
    }
}

pub(super) fn builtin_export(source: &str, export: &str) -> Option<ResolvedCallee> {
    let bare = source.strip_prefix("node:").unwrap_or(source);
    let member = export.strip_prefix("default.").unwrap_or(export);
    match bare {
        "child_process"
            if matches!(member, "execFile" | "execFileSync" | "spawn" | "spawnSync") =>
        {
            Some(ResolvedCallee::Spec(WrapperSpec {
                program_index: Some(0),
                argv_index: 1,
                includes_api: true,
            }))
        }
        "execa" if matches!(export, "execa" | "execaSync" | "default") => {
            Some(ResolvedCallee::Spec(WrapperSpec {
                program_index: Some(0),
                argv_index: 1,
                includes_api: true,
            }))
        }
        "util" if member == "promisify" => Some(ResolvedCallee::Promisify),
        _ => None,
    }
}
