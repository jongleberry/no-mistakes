use super::{meta_property, simple_url_path, Argument, AstKind, Expression, PathOrigin, Projector};
use oxc_span::GetSpan;

impl<'a> Projector<'a, '_> {
    /// A URL is mutable even under a const binding. Only another native URL
    /// constructor may see the object, and only as its base argument.
    pub(super) fn directory_url(
        &mut self,
        base: &Expression<'a>,
        child: &str,
        depth: usize,
    ) -> Option<PathOrigin> {
        let Expression::Identifier(id) = base.get_inner_expression() else {
            return None;
        };
        let symbol = self.binding_symbol(id)?;
        if self.exported.contains(&symbol.index()) || !simple_url_path(child) {
            return None;
        }
        let init = self.const_init(id)?;
        let Expression::NewExpression(url) = init.get_inner_expression() else {
            return None;
        };
        let [Argument::StringLiteral(directory), source] = url.arguments.as_slice() else {
            return None;
        };
        if !self.stable_constructor(&url.callee)
            || !directory.value.ends_with('/')
            || !meta_property(source.as_expression()?, "url")
            || !self.module_meta_paths_stable()
        {
            return None;
        }
        let semantic = self.semantic;
        for reference in semantic.scoping().get_resolved_references(symbol) {
            let node = reference.node_id();
            let AstKind::NewExpression(read) = semantic.nodes().parent_kind(node) else {
                return None;
            };
            if read.arguments.len() != 2
                || read.arguments[0].as_expression().is_none()
                || read.arguments[1].span() != semantic.nodes().kind(node).span()
                || !self.stable_constructor(&read.callee)
            {
                return None;
            }
        }
        let path = self.origin(init, depth + 1);
        (!path.dynamic
            && !path.inexact_components
            && path.trailing_path_separator
            && !path.url_query_or_fragment)
            .then_some(path)
    }

    fn stable_constructor(&mut self, callee: &Expression<'a>) -> bool {
        let Expression::Identifier(id) = callee.get_inner_expression() else {
            return false;
        };
        let scoping = self.semantic.scoping();
        self.node_url_constructor(callee)
            && match self.binding_symbol(id) {
                Some(symbol) => {
                    scoping.get_resolved_reference_ids(symbol).len() <= 256
                        && scoping
                            .get_resolved_references(symbol)
                            .all(|r| !r.flags().is_write())
                }
                None => scoping
                    .root_unresolved_references()
                    .get(&oxc_str::Ident::from("URL"))
                    .is_none_or(|refs| {
                        refs.len() <= 256
                            && refs
                                .iter()
                                .all(|r| !scoping.get_reference(*r).flags().is_write())
                    }),
            }
    }
}
