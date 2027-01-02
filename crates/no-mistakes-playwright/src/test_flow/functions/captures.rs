use crate::test_flow::Param;
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};

/// Parameters whose references all stay in the helper's own function body.
/// Containers can omit a function body that is only stored, so a use hidden
/// inside a nested callback must make single-use proof fail closed.
pub(super) fn same_function_params(
    semantic: &Semantic<'_>,
    function: NodeId,
    params: &[Param],
    rest: Option<SymbolId>,
) -> FxHashSet<SymbolId> {
    params
        .iter()
        .flat_map(symbols)
        .chain(rest)
        .filter(|symbol| stays_in_function(semantic, function, *symbol))
        .collect()
}

fn symbols(param: &Param) -> impl Iterator<Item = SymbolId> + '_ {
    let (name, object) = match param {
        Param::Name(symbol, _) => (Some(*symbol), None),
        Param::Object(properties) => (None, Some(properties.iter().map(|(_, symbol, _)| *symbol))),
    };
    name.into_iter().chain(object.into_iter().flatten())
}

fn stays_in_function(semantic: &Semantic<'_>, function: NodeId, symbol: SymbolId) -> bool {
    semantic.symbol_references(symbol).all(|reference| {
        let mut current = reference.node_id();
        while current != function {
            let parent = semantic.nodes().parent_id(current);
            if parent == function {
                return true;
            }
            if parent == current
                || matches!(
                    semantic.nodes().kind(parent),
                    AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
                )
            {
                return false;
            }
            current = parent;
        }
        true
    })
}
