use super::{PathAnchor, PathOrigin, PathValueKind, Projector};
use oxc_ast::{ast::IdentifierReference, AstKind};
use oxc_span::GetSpan;

impl<'a> Projector<'a, '_> {
    pub(super) fn identifier(&mut self, id: &IdentifierReference<'a>, depth: usize) -> PathOrigin {
        if id.name == "undefined" && self.binding_symbol(id).is_none() {
            return PathOrigin {
                nullish: true,
                value_kind: PathValueKind::Scalar,
                ..PathOrigin::unknown()
            };
        }
        let global = matches!(id.name.as_str(), "__dirname" | "__filename");
        if global && self.binding_symbol(id).is_none() {
            let mut origin = PathOrigin::anchored(PathAnchor::Module);
            if id.name == "__filename" || !self.commonjs_paths_stable() {
                origin.mark_inexact();
            }
            return origin;
        }
        match self.const_init(id) {
            Some(init) => {
                let mut origin = self.origin(init, depth + 1);
                bind_temp_choices(&mut origin, init.span().start);
                if origin.getter.is_some()
                    || (!origin.alternatives.is_empty()
                        && origin
                            .atoms()
                            .iter()
                            .any(|atom| atom.environment().is_some() || atom.getter.is_some()))
                    || (origin.anchor == PathAnchor::SharedTemp && origin.captured_env.is_some())
                {
                    return captured_unknown(&origin);
                }
                if origin.env.is_some() && origin.captured_env.is_none() {
                    let symbol = self.binding_symbol(id).unwrap();
                    let node = self.semantic.scoping().symbol_declaration(symbol);
                    let nodes = self.semantic.nodes();
                    let entry = if nodes.ancestors(node).any(|node| {
                        matches!(
                            node.kind(),
                            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
                        )
                    }) {
                        if origin.anchor == PathAnchor::SharedTemp && !self.entry_tmpdir(init, 0) {
                            return captured_unknown(&origin);
                        }
                        let Some(entry) = self.entry_capture(node) else {
                            return captured_unknown(&origin);
                        };
                        Some(entry)
                    } else {
                        if origin.anchor == PathAnchor::SharedTemp {
                            return captured_unknown(&origin);
                        }
                        None
                    };
                    origin.captured_env = origin.env.take().map(|name| {
                        Box::new(super::super::CapturedEnv {
                            name,
                            offset: init.span().start,
                            entry,
                        })
                    });
                    if let Some(hint) = &mut origin.env_diagnostic {
                        hint.captured = true;
                    }
                }
                self.value_requirement(id, origin)
            }
            None => {
                let mut origin = self
                    .destructured_origin(id, depth)
                    .or_else(|| self.loop_binding(id))
                    .or_else(|| self.param_origin(id))
                    .or_else(|| self.owned_binding(id, depth))
                    .unwrap_or_else(PathOrigin::unknown);
                if origin.param.is_none()
                    && origin.environment().is_none()
                    && origin.anchor == PathAnchor::Unknown
                {
                    origin.reassigned_at = self.reassigned_parameter(id);
                }
                self.value_requirement(id, origin)
            }
        }
    }

    fn entry_capture(&self, declaration: oxc_syntax::node::NodeId) -> Option<u32> {
        let nodes = self.semantic.nodes();
        let statement = nodes.parent_id(declaration);
        let AstKind::VariableDeclaration(variable) = nodes.kind(statement) else {
            return None;
        };
        let body = nodes.parent_id(statement);
        let AstKind::FunctionBody(statements) = nodes.kind(body) else {
            return None;
        };
        let AstKind::Function(function) = nodes.parent_kind(body) else {
            return None;
        };
        (function.is_declaration()
            && !function.generator
            && function.params.items.is_empty()
            && function.params.rest.is_none()
            && variable.declarations.len() == 1
            && statements.statements.first()?.span() == variable.span)
            .then_some(function.span.start)
    }
}

fn captured_unknown(origin: &PathOrigin) -> PathOrigin {
    let mut unknown = PathOrigin::unknown();
    if let [atom] = origin.atoms() {
        unknown.env_diagnostic = atom.env_diagnostic.clone();
        if let Some(hint) = &mut unknown.env_diagnostic {
            hint.captured = true;
        }
        unknown.captured_getter = atom.getter.or(atom.captured_getter);
    }
    unknown
}

pub(super) fn bind_temp_choices(origin: &mut PathOrigin, initializer: u32) {
    let Some(first) = origin.alternatives.first() else {
        return;
    };
    if origin
        .alternatives
        .iter()
        .any(|atom| atom.temp_sites.is_empty())
    {
        return;
    }
    // Aliases of one allocation choice stay correlated across suffixes.
    let new_choice = first.temp_choice.is_empty()
        || origin
            .alternatives
            .iter()
            .any(|atom| atom.temp_choice != first.temp_choice);
    let keep_suffix = !new_choice
        && !first.suffix_choice.is_empty()
        && distinct_suffix_choices(&origin.alternatives, &first.suffix_choice.binding);
    for (index, atom) in origin.alternatives.iter_mut().enumerate() {
        if new_choice {
            atom.temp_choice = vec![initializer];
        }
        // Reads of this binding also select the same suffix within an allocation.
        if !keep_suffix {
            atom.suffix_choice = super::super::SuffixChoice::single(index, initializer);
        }
    }
}

fn distinct_suffix_choices(alternatives: &[PathOrigin], binding: &[u32]) -> bool {
    let mut seen = 0u32;
    for atom in alternatives {
        if atom.suffix_choice.binding != binding || seen & atom.suffix_choice.ordinals != 0 {
            return false;
        }
        seen |= atom.suffix_choice.ordinals;
    }
    true
}
