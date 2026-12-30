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
        if !collect_parsed_payload(payload, bindings, &mut usages)
            && !collect_wrapped_type(payload, bindings, &mut usages)
            && !gaps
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
    let fragment = format!("{TYPE_PREFIX}{payload}");
    with_jsdoc_ts(&fragment, |program, _, ok| {
        if !ok {
            return false;
        }
        let [Statement::TSTypeAliasDeclaration(alias)] = program.body.as_slice() else {
            return false;
        };
        let mut visitor = BindingRefVisitor::new(bindings, usages);
        visitor.visit_ts_type(&alias.type_annotation);
        true
    })
}

/// Translate common Closure wrappers to their TS equivalents. Only a
/// successful parse of the complete type can supply binding references.
fn collect_wrapped_type(
    payload: &str,
    bindings: &[ImportedBinding],
    usages: &mut [BindingUsage],
) -> bool {
    let ty = payload.strip_suffix('=').unwrap_or(payload).trim_end();
    let ty = ty.strip_prefix("...").unwrap_or(ty).trim_start();
    let ty = ty.strip_prefix(['?', '!']).unwrap_or(ty);
    let ty = ty.replace(".<", "<");
    if let Some(rest) = ty.strip_prefix("function(...") {
        let signature = format!("(...args: {}", rest.replacen("):", ") =>", 1));
        return collect_parsed_payload(&signature, bindings, usages);
    }
    ty != payload && collect_parsed_payload(&ty, bindings, usages)
}
