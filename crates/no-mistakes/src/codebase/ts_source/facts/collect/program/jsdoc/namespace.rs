//! Resolve local JSDoc `@import` bindings (including `* as ns` member reads)
//! against collected JSDoc type payloads using `oxc`.
use super::collector::with_jsdoc_ts;
use super::namespace_visit::{BindingRefVisitor, BindingUsage};
use super::{JsdocImportGap, JsdocSymbolImport};
use oxc_ast::ast::Statement;
use oxc_ast_visit::Visit;

const TYPE_PREFIX: &str = "type T = ";

pub(super) struct ImportedBinding {
    pub(super) index: usize,
    pub(super) local: String,
    pub(super) is_namespace: bool,
}

pub(super) fn resolve_imported_bindings(
    symbol_imports: &mut [JsdocSymbolImport],
    gaps: &mut Vec<JsdocImportGap>,
    bindings: &[ImportedBinding],
    payloads: &[(u32, String)],
) {
    let mut usages = vec![BindingUsage::default(); bindings.len()];
    for &(line, ref payload) in payloads {
        if !payload.contains('\\') && !bindings.iter().any(|b| payload.contains(&b.local)) {
            continue;
        }
        if collect_parsed_payload(payload, bindings, &mut usages) {
            continue;
        }
        // An unreadable type can still use a binding. Keep its possible
        // exports live alongside the gap, without inferring a member by text.
        for (binding, usage) in bindings.iter().zip(&mut usages) {
            if payload.contains(&binding.local) || payload.contains('\\') {
                usage.seen = true;
                usage.whole = true;
            }
        }
        if !gaps
            .iter()
            .any(|gap| gap.line == line && gap.text == *payload)
        {
            gaps.push(JsdocImportGap {
                line,
                text: payload.clone(),
            });
        }
    }
    for (binding, usage) in bindings.iter().zip(usages) {
        symbol_imports[binding.index].used_in_jsdoc = usage.seen;
        if binding.is_namespace {
            symbol_imports[binding.index].members = if usage.whole {
                None
            } else {
                Some(usage.members.into_iter().collect())
            };
        }
    }
}

fn collect_parsed_payload(
    payload: &str,
    bindings: &[ImportedBinding],
    usages: &mut [BindingUsage],
) -> bool {
    let mut fragment = format!("{TYPE_PREFIX}{payload}");
    let mut functions = 0;
    // Bound reparses of hostile or malformed comments. Each retry consumes
    // one Closure wrapper at the location Oxc rejected.
    for _ in 0..32 {
        let result = with_jsdoc_ts(&fragment, |program, diagnostic, ok| {
            if ok {
                if let [Statement::TSTypeAliasDeclaration(alias)] = program.body.as_slice() {
                    BindingRefVisitor::new(bindings, usages).visit_ts_type(&alias.type_annotation);
                    return Ok(());
                }
            }
            Err(diagnostic)
        });
        match result {
            Ok(()) => return true,
            Err(Some(offset)) if translate_wrapper(&mut fragment, offset, &mut functions) => {}
            _ => return false,
        }
    }
    false
}

/// Oxc accepts TypeScript tuples, including rest and labeled elements.
/// Represent Closure parameters as a tuple and visit the return type as
/// another union arm. Only type references matter for this projection.
fn translate_wrapper(text: &mut String, offset: usize, functions: &mut usize) -> bool {
    let (before, after) = text.split_at(offset);
    let start = before.trim_end();
    let tail = after.trim_start();
    let pos = text.len() - tail.len();
    if tail.starts_with('(') && start.ends_with("function") {
        text.replace_range(start.len() - "function".len()..pos + 1, "[");
        *functions += 1;
    } else if let Some(rest) = tail.strip_prefix(')').filter(|_| *functions > 0) {
        let rest = rest.trim_start();
        if let Some(ret) = rest.strip_prefix(':') {
            text.replace_range(pos..text.len() - ret.len(), "] | ");
        } else {
            text.replace_range(pos..pos + 1, "]");
        }
        *functions -= 1;
    } else if tail.starts_with('<') && start.ends_with('.') {
        text.remove(start.len() - 1);
    } else if tail.starts_with('=') && !tail.starts_with("=>") {
        text.remove(pos);
    } else if tail.starts_with("...") && start == TYPE_PREFIX.trim_end() {
        text.replace_range(pos..pos + 3, "");
    } else if tail.starts_with('*') {
        text.replace_range(pos..pos + 1, "unknown");
    } else {
        return false;
    }
    true
}
