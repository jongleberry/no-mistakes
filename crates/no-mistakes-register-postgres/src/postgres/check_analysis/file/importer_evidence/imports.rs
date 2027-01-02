//! A local named re-export forwards an import just like an export-from.
//! Keep every forwarding edge alongside any unsafe use of the local binding.
use super::{js_literal, module_export_name, observed, reads, HashSet, Hazard, Semantic};
use oxc_ast::ast::{ImportDeclaration, ImportDeclarationSpecifier};
use oxc_ast::AstKind;

pub(super) fn record(
    import: &ImportDeclaration<'_>,
    specifier: &ImportDeclarationSpecifier<'_>,
    scanned: Option<&(HashSet<String>, Semantic<'_>)>,
    hazards: &mut Vec<Hazard>,
) {
    let mut hazard = Hazard {
        specifier: js_literal(&import.source).into_owned(),
        name: None,
        strings_too: true,
        observed: false,
        forwards_as: None,
    };
    let ImportDeclarationSpecifier::ImportSpecifier(named) = specifier else {
        return hazards.push(hazard);
    };
    if named.import_kind.is_type() {
        return;
    }
    hazard.name = Some(module_export_name(&named.imported).into_owned());
    if let (Some((mutated, semantic)), Some(id)) = (scanned, named.local.symbol_id.get()) {
        for reference in semantic
            .scoping()
            .get_resolved_references(id)
            .filter(|r| !r.is_type())
        {
            if let AstKind::ExportSpecifier(export) =
                semantic.nodes().parent_kind(reference.node_id())
            {
                hazards.push(Hazard {
                    specifier: hazard.specifier.clone(),
                    name: hazard.name.clone(),
                    strings_too: true,
                    observed: false,
                    forwards_as: Some(module_export_name(&export.exported).into_owned()),
                });
            }
        }
        let proven = |strings| {
            reads::only_reads_symbol(
                semantic,
                id,
                strings,
                mutated.contains(named.local.name.as_str()),
            )
        };
        if proven(false)
            || reads::lookup::calls_only(semantic, id)
            || observed::only_each(semantic, id)
        {
            return;
        }
        hazard.strings_too = !proven(true);
        hazard.observed = observed::only_observed(semantic, &named.local);
    }
    hazards.push(hazard);
}
