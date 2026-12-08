use crate::fetch::helper_url::{ConstUrlExpr, TemplatePart};
use crate::fetch::types::{SkippedHttpHelperReason, UrlExtraction};
use crate::fetch::visitor::FetchVisitor;

const MAX_CONST_DEPTH: usize = 8;
const MAX_EXPANDED_PARTS: usize = 64;

pub(crate) enum FlatPart {
    Static(String),
    Dynamic,
}

fn push_part(out: &mut Vec<FlatPart>, part: FlatPart) -> bool {
    if out.len() >= MAX_EXPANDED_PARTS {
        return false;
    }
    out.push(part);
    true
}

pub(crate) fn expand_const_expr(
    expr: &ConstUrlExpr,
    visitor: &FetchVisitor<'_>,
    depth: usize,
    out: &mut Vec<FlatPart>,
) -> bool {
    if depth >= MAX_CONST_DEPTH {
        return push_part(out, FlatPart::Dynamic);
    }
    match expr {
        ConstUrlExpr::Literal(text) => push_part(out, FlatPart::Static(text.clone())),
        ConstUrlExpr::Template(parts) => expand_template_parts(parts, visitor, depth + 1, out),
        ConstUrlExpr::Alias(ref_id) => {
            if let Some(target) = visitor
                .const_url_references
                .get(ref_id)
                .and_then(|sym| visitor.const_url_bindings.get(sym))
            {
                expand_const_expr(target, visitor, depth + 1, out)
            } else {
                push_part(out, FlatPart::Dynamic)
            }
        }
    }
}

pub(crate) fn expand_template_parts(
    parts: &[TemplatePart],
    visitor: &FetchVisitor<'_>,
    depth: usize,
    out: &mut Vec<FlatPart>,
) -> bool {
    for part in parts {
        let ok = match part {
            TemplatePart::Static(text) => push_part(out, FlatPart::Static(text.clone())),
            TemplatePart::Dynamic => push_part(out, FlatPart::Dynamic),
            TemplatePart::Ref(ref_id) => {
                if depth < MAX_CONST_DEPTH {
                    if let Some(target) = visitor
                        .const_url_references
                        .get(ref_id)
                        .and_then(|sym| visitor.const_url_bindings.get(sym))
                    {
                        expand_const_expr(target, visitor, depth + 1, out)
                    } else {
                        push_part(out, FlatPart::Dynamic)
                    }
                } else {
                    push_part(out, FlatPart::Dynamic)
                }
            }
        };
        if !ok {
            return false;
        }
    }
    true
}

pub(crate) fn finalize_expanded(
    ok: bool,
    raw_parts: Vec<FlatPart>,
    raw_path: String,
) -> Result<UrlExtraction, SkippedHttpHelperReason> {
    if !ok {
        return Err(SkippedHttpHelperReason::DynamicUrl);
    }
    finalize_parts(raw_parts, raw_path)
}

pub(crate) fn finalize_parts(
    raw_parts: Vec<FlatPart>,
    raw_path: String,
) -> Result<UrlExtraction, SkippedHttpHelperReason> {
    let mut parts: Vec<FlatPart> = Vec::new();
    for part in raw_parts {
        match part {
            FlatPart::Static(text) if text.is_empty() => {}
            FlatPart::Static(text) => {
                if let Some(FlatPart::Static(prev)) = parts.last_mut() {
                    prev.push_str(&text);
                } else {
                    parts.push(FlatPart::Static(text));
                }
            }
            FlatPart::Dynamic => parts.push(FlatPart::Dynamic),
        }
    }
    if parts.is_empty() {
        return Err(SkippedHttpHelperReason::DynamicUrl);
    }
    if let [FlatPart::Static(path)] = parts.as_slice() {
        return Ok(UrlExtraction {
            path: path.clone(),
            raw_path,
            is_dynamic: false,
            is_unsupported: false,
        });
    }
    let FlatPart::Static(prefix) = &parts[0] else {
        return Err(SkippedHttpHelperReason::DynamicUrl);
    };
    if !prefix.starts_with('/') || prefix.starts_with("//") {
        return Err(SkippedHttpHelperReason::NonRootRelativeUrl);
    }
    let mut segments: Vec<(String, bool)> = vec![(String::new(), false)];
    for part in &parts {
        match part {
            FlatPart::Static(text) => {
                let cutoff = text.find(['?', '#']);
                let slice = cutoff.map_or(text.as_str(), |idx| &text[..idx]);
                for ch in slice.chars() {
                    if ch == '/' {
                        segments.push((String::new(), false));
                    } else if let Some((seg, _)) = segments.last_mut() {
                        seg.push(ch);
                    }
                }
                if cutoff.is_some() {
                    break;
                }
            }
            FlatPart::Dynamic => {
                if let Some((_, has_dynamic)) = segments.last_mut() {
                    *has_dynamic = true;
                }
            }
        }
    }
    if segments.len() > 2
        && segments
            .last()
            .is_some_and(|(s, dyn_)| s.is_empty() && !dyn_)
    {
        segments.pop();
    }
    let Some((first_seg, first_dynamic)) = segments.get(1) else {
        return Err(SkippedHttpHelperReason::DynamicUrl);
    };
    if *first_dynamic || (first_seg.is_empty() && segments.len() > 2) {
        return Err(SkippedHttpHelperReason::DynamicUrl);
    }
    let mut has_path_dynamic = false;
    let mut normalized = String::new();
    for (seg, is_dyn) in &segments[1..] {
        normalized.push('/');
        if *is_dyn {
            has_path_dynamic = true;
            normalized.push('*');
        } else {
            normalized.push_str(seg);
        }
    }
    Ok(UrlExtraction {
        path: normalized,
        raw_path,
        is_dynamic: has_path_dynamic,
        is_unsupported: false,
    })
}
