use super::extract_held_client::HeldClientCheckout;
use oxc_ast::ast::{Statement, VariableDeclarationKind};
use oxc_span::GetSpan;

// A checkout declared with `let`/`const` directly in a nested block has no
// scope when the enclosing list is collected, because the block's lexical scope
// does not exist yet. Once the collector enters the block, its scope id is the
// declaring scope of those names. Checkouts declared anywhere else (a deeper
// block, a switch case, a `var`) keep `None`, so no release is tied to them.
pub(super) fn resolve_block_local_scopes(
    checkouts: &mut [HeldClientCheckout],
    statements: &[Statement<'_>],
    scope: usize,
) {
    let (Some(first), Some(last)) = (statements.first(), statements.last()) else {
        return;
    };
    let (start, end) = (first.span().start, last.span().end);
    for checkout in checkouts.iter_mut() {
        let offset = checkout.connect_call_start;
        if offset < start || end <= offset {
            continue;
        }
        let names = checkout.client_names.iter().chain(&checkout.hidden_names);
        let tied: Vec<bool> = names
            .map(|name| declares_checkout(statements, name, offset))
            .collect();
        let (clients, hidden) = tied.split_at(checkout.client_names.len());
        fill(&mut checkout.client_scopes, clients, scope);
        fill(&mut checkout.hidden_scopes, hidden, scope);
    }
}

fn fill(scopes: &mut [Option<usize>], tied: &[bool], scope: usize) {
    for (slot, tied) in scopes.iter_mut().zip(tied) {
        if *tied && slot.is_none() {
            *slot = Some(scope);
        }
    }
}

// Only the `let`/`const` declarator that initializes the checkout counts.
fn declares_checkout(statements: &[Statement<'_>], name: &str, offset: u32) -> bool {
    statements.iter().any(|stmt| {
        let Statement::VariableDeclaration(decl) = stmt else {
            return false;
        };
        decl.kind != VariableDeclarationKind::Var
            && decl.declarations.iter().any(|item| {
                item.span.start <= offset
                    && offset < item.span.end
                    && item
                        .id
                        .get_binding_identifiers()
                        .iter()
                        .any(|id| id.name == name)
            })
    })
}
