use oxc_ast::{
    ast::{BindingPattern, Program},
    AstKind,
};
use oxc_span::{GetSpan, Span};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Index {
    locals: BTreeMap<String, Option<Span>>,
    single_use_imports: BTreeSet<String>,
}

impl super::FnMap<'_> {
    fn index(&self) -> &Index {
        self.declarations.get_or_init(|| collect(self.program))
    }

    pub(in crate::integration_tests::test_config) fn declarations(
        &self,
    ) -> &BTreeMap<String, Option<Span>> {
        &self.index().locals
    }

    // Even a constant import can be mutated via another read or alias.
    pub(in crate::integration_tests::test_config) fn single_use_import(&self, name: &str) -> bool {
        self.index().single_use_imports.contains(name)
    }
}

/// Index module bindings. Only record a span when the
/// initializer or function body accounts for the entire declaration.
fn collect(program: &Program<'_>) -> Index {
    let semantic = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let symbols = semantic.scoping();
    let mut index = Index::default();
    // A second binding from the same module can expose the very same object,
    // including a namespace import alongside a named import.
    let mut imports = BTreeMap::new();
    for statement in &program.body {
        if let oxc_ast::ast::Statement::ImportDeclaration(import) = statement {
            super::super::add_es_import_bindings(import, &mut imports);
        }
    }
    let mut by_source = BTreeMap::new();
    for (name, import) in imports {
        by_source
            .entry(import.source)
            .and_modify(|local| *local = None)
            .or_insert(Some(name));
    }
    index
        .single_use_imports
        .extend(by_source.into_values().flatten());
    for (name, &id) in symbols.get_bindings(symbols.root_scope_id()) {
        if symbols.symbol_flags(id).is_import() {
            if symbols.get_resolved_reference_ids(id).len() != 1 {
                index.single_use_imports.remove(name.as_str());
            }
            continue;
        }
        let span = if symbols.symbol_is_mutated(id) || !symbols.symbol_redeclarations(id).is_empty()
        {
            None
        } else {
            match semantic.nodes().kind(symbols.symbol_declaration(id)) {
                AstKind::VariableDeclarator(var)
                    if matches!(var.id, BindingPattern::BindingIdentifier(_)) =>
                {
                    var.init.as_ref().map(GetSpan::span)
                }
                AstKind::Function(f) if !f.params.has_parameter() => {
                    f.body.as_ref().map(|body| body.span)
                }
                _ => None,
            }
        };
        index.locals.insert(name.to_string(), span);
    }
    index
}
