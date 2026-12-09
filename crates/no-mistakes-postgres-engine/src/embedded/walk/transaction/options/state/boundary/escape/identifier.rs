use super::ScopeVisitor;
use oxc_ast::ast::IdentifierReference;

pub(super) fn mutate_identifier(
    visitor: &mut ScopeVisitor<'_>,
    id: &IdentifierReference<'_>,
    honor_receiver_exemption: bool,
) {
    if honor_receiver_exemption
        && visitor
            .transaction_options
            .option_receiver_reads
            .get_mut()
            .contains(&id.span.start)
    {
        return;
    }
    let Some(identity) = visitor
        .lookup(id.name.as_str())
        .and_then(|binding| binding.value_identity)
    else {
        return;
    };
    let origin = visitor
        .transaction_options
        .aliases
        .get(&identity)
        .map(|captured| captured.identity)
        .unwrap_or(identity);
    visitor.transaction_options.mutated.insert(origin);
}
