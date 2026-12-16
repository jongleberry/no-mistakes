use super::dockerfile_param::{
    expand_word_depth, matching_brace, split_param_registry_port, strip_line_continuations,
    unescape_single,
};
use rustc_hash::FxHashMap;
use tree_sitter::Node;

pub(super) const MAX_EXPANDED_BYTES: usize = 64 * 1024;
pub(super) const MAX_SCOPE_BYTES: usize = 256 * 1024;
const MAX_VAR_DEPTH: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ArgValue {
    Known(String),
    Unset,
    Unresolved(String),
}

impl ArgValue {
    pub(super) fn byte_len(&self) -> usize {
        match self {
            Self::Known(s) | Self::Unresolved(s) => s.len(),
            Self::Unset => 0,
        }
    }
}

pub(super) type ArgScope = FxHashMap<String, ArgValue>;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ExpandError {
    Unresolved(String),
    BudgetExceeded,
}

struct ExpandCtx<'a> {
    source: &'a str,
    double_quoted: bool,
    primary: &'a ArgScope,
    fallback: Option<&'a ArgScope>,
}

pub(super) fn eval_var_expr(
    expr: &str,
    primary: &ArgScope,
    fallback: Option<&ArgScope>,
) -> Result<String, ExpandError> {
    eval_var_expr_depth(expr, primary, fallback, 0)
}

pub(super) fn eval_var_expr_depth(
    expr: &str,
    primary: &ArgScope,
    fallback: Option<&ArgScope>,
    depth: usize,
) -> Result<String, ExpandError> {
    if depth > MAX_VAR_DEPTH {
        return Err(ExpandError::BudgetExceeded);
    }
    let bytes = expr.as_bytes();
    let mut name_end = 0;
    while name_end < bytes.len()
        && (bytes[name_end].is_ascii_alphanumeric() || bytes[name_end] == b'_')
        && (name_end > 0 || !bytes[name_end].is_ascii_digit())
    {
        name_end += 1;
    }
    let (name, rest) = (&expr[..name_end], &expr[name_end..]);
    if name.is_empty() {
        return Err(ExpandError::Unresolved(expr.to_owned()));
    }
    let val = match lookup(name, primary, fallback) {
        Some(ArgValue::Unresolved(u)) => return Err(ExpandError::Unresolved(u.clone())),
        Some(ArgValue::Known(v)) => Some(v.as_str()),
        Some(ArgValue::Unset) | None => None,
    };
    let expand = |w| expand_word_depth(w, false, primary, fallback, depth + 1);
    if let Some(d) = rest.strip_prefix(":-") {
        return val
            .filter(|v| !v.is_empty())
            .map_or_else(|| expand(d), |v| Ok(v.to_owned()));
    }
    if let Some(a) = rest.strip_prefix(":+") {
        return val
            .filter(|v| !v.is_empty())
            .map_or_else(|| Ok(String::new()), |_| expand(a));
    }
    if let Some(d) = rest.strip_prefix('-') {
        return val.map_or_else(|| expand(d), |v| Ok(v.to_owned()));
    }
    if let Some(a) = rest.strip_prefix('+') {
        return val.map_or_else(|| Ok(String::new()), |_| expand(a));
    }
    if rest.is_empty() {
        return val
            .map(str::to_owned)
            .ok_or_else(|| ExpandError::Unresolved(name.to_owned()));
    }
    Err(ExpandError::Unresolved(expr.to_owned()))
}

fn lookup<'a>(
    name: &str,
    primary: &'a ArgScope,
    fallback: Option<&'a ArgScope>,
) -> Option<&'a ArgValue> {
    primary
        .get(name)
        .or_else(|| fallback.and_then(|scope| scope.get(name)))
}

pub(super) fn push_bounded(out: &mut String, segment: &str) -> Result<(), ExpandError> {
    if out.len().saturating_add(segment.len()) > MAX_EXPANDED_BYTES {
        return Err(ExpandError::BudgetExceeded);
    }
    out.push_str(segment);
    Ok(())
}

mod ast;
pub(super) use ast::expand_ast_node;
