//! Binding identity for Node path helpers whose component boundaries are trusted.
use super::{PathAnchor, PathOrigin, PathValueKind, Projector};
use crate::module_facts::modules::name as export_name;
use oxc_ast::{ast::*, AstKind};
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;

impl<'a> Projector<'a, '_> {
    pub(super) fn join_call(
        &mut self,
        call: &CallExpression<'a>,
        name: &str,
        receiver: Option<&str>,
        depth: usize,
    ) -> PathOrigin {
        let callee = call.callee.get_inner_expression();
        let native = self.node_path_helper(callee, name, &call.arguments);
        if !native && receiver.is_some_and(|r| !matches!(r, "path" | "posix" | "win32")) {
            return PathOrigin::unknown();
        }
        let mut acc: Option<PathOrigin> = None;
        let arguments = if native && name == "normalize" {
            &call.arguments[..call.arguments.len().min(1)]
        } else {
            &call.arguments
        };
        for (index, argument) in arguments.iter().enumerate() {
            let argument = argument
                .as_expression()
                .map(Expression::get_inner_expression);
            let part = argument.map_or_else(PathOrigin::unknown, |e| self.origin(e, depth + 1));
            // An empty first argument does not make a later absolute component relative.
            if native
                && name == "join"
                && acc.is_none()
                && index + 1 < arguments.len()
                && part.anchor == PathAnchor::Relative
                && part.segments.is_empty()
                && argument
                    .and_then(|arg| self.path_text(arg, depth + 1))
                    .is_some_and(|text| text.is_empty())
            {
                continue;
            }
            acc = Some(acc.take().map_or(part.clone(), |prefix| match name {
                "resolve" => prefix.resolve_append(part),
                "join" if native => prefix.join_append(part),
                _ => prefix.append(part),
            }));
        }
        let mut path = acc.unwrap_or_else(PathOrigin::unknown);
        if native && name != "resolve" {
            path.normalized_parent_steps();
        }
        if !native {
            path.mark_inexact();
        } else if name == "normalize" {
            path.normalize_glob_evidence();
        } else if name == "resolve" {
            path.resolve_relative_base();
        }
        path.with_value_kind(PathValueKind::Scalar)
    }

    pub(super) fn node_path_helper(
        &mut self,
        callee: &Expression<'a>,
        name: &str,
        arguments: &[Argument<'a>],
    ) -> bool {
        let (id, namespace) = match callee {
            Expression::Identifier(id) => (id, false),
            Expression::StaticMemberExpression(member) => {
                let Expression::Identifier(id) = member.object.get_inner_expression() else {
                    return false;
                };
                (id, true)
            }
            _ => return false,
        };
        let Some(symbol) = self.binding_symbol(id) else {
            return false;
        };
        let nodes = self.semantic.nodes();
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
            return namespace && name == "join" && self.required_path_join(id, symbol);
        };
        let module = crate::ast::js_literal(&import.source);
        let module = module.strip_prefix("node:").unwrap_or(&module);
        if import.import_kind.is_type()
            || !(module == "path"
                || (module == "path/posix"
                    && matches!(name, "join" | "dirname")
                    && literal_slash_parts(arguments)))
        {
            return false;
        }
        match nodes.kind(declaration) {
            AstKind::ImportSpecifier(binding) if !namespace => {
                !binding.import_kind.is_type()
                    && matches!(&binding.imported, ModuleExportName::IdentifierName(imported) if imported.name == name)
            }
            AstKind::ImportSpecifier(binding) => {
                !binding.import_kind.is_type()
                    && export_name(&binding.imported) == "default"
                    && self.default_path_members_stable()
            }
            AstKind::ImportNamespaceSpecifier(_) => namespace,
            AstKind::ImportDefaultSpecifier(_) => namespace && self.default_path_members_stable(),
            _ => false,
        }
    }

    fn default_path_members_stable(&mut self) -> bool {
        if let Some(stable) = self.immutable.default_path_members {
            return stable;
        }
        // The same mutable object is available from each default binding and
        // via a namespace's default member. Audit their uses once per file.
        let stable = self
            .semantic
            .nodes()
            .program()
            .body
            .iter()
            .all(|statement| {
                let Statement::ImportDeclaration(import) = statement else {
                    return true;
                };
                import.import_kind.is_type()
                    || !path_family(crate::ast::js_literal(&import.source).as_ref())
                    || import.specifiers.iter().flatten().all(|specifier| {
                        path_object_binding(specifier)
                            .is_none_or(|symbol| self.path_object_calls_only(symbol))
                    })
            });
        self.immutable.default_path_members = Some(stable);
        stable
    }

    pub(super) fn path_object_calls_only(&self, symbol: SymbolId) -> bool {
        let semantic = self.semantic;
        !self.exported.contains(&symbol.index())
            && semantic.scoping().get_resolved_references(symbol).all(|reference| {
                let member = semantic.nodes().parent_id(reference.node_id());
                let AstKind::StaticMemberExpression(access) = semantic.nodes().kind(member) else {
                    return false;
                };
                matches!(access.property.name.as_str(),
                    "basename" | "dirname" | "extname" | "format" | "isAbsolute" | "join"
                        | "normalize" | "parse" | "relative" | "resolve" | "toNamespacedPath")
                    && matches!(semantic.nodes().parent_kind(member),
                        AstKind::CallExpression(call) if call.callee.get_inner_expression().span() == access.span)
            })
    }
}

pub(in super::super) fn path_loaded_without_bindings(
    facts: &crate::module_facts::TypeScriptModuleFacts,
) -> bool {
    facts
        .loads
        .iter()
        .chain(&facts.created_requires)
        .any(|load| path_family(&load.specifier))
}

fn literal_slash_parts(arguments: &[Argument<'_>]) -> bool {
    arguments.iter().all(|arg| {
        matches!(arg.as_expression().map(Expression::get_inner_expression),
            Some(Expression::StringLiteral(text))
                if !crate::ast::js_literal(text).contains(['\\', ':']))
    })
}

fn path_family(module: &str) -> bool {
    matches!(
        module.strip_prefix("node:").unwrap_or(module),
        "path" | "path/posix" | "path/win32"
    )
}

fn path_object_binding(specifier: &ImportDeclarationSpecifier<'_>) -> Option<SymbolId> {
    match specifier {
        ImportDeclarationSpecifier::ImportDefaultSpecifier(binding) => {
            binding.local.symbol_id.get()
        }
        ImportDeclarationSpecifier::ImportNamespaceSpecifier(binding) => {
            binding.local.symbol_id.get()
        }
        ImportDeclarationSpecifier::ImportSpecifier(binding)
            if !binding.import_kind.is_type() && export_name(&binding.imported) == "default" =>
        {
            binding.local.symbol_id.get()
        }
        _ => None,
    }
}
