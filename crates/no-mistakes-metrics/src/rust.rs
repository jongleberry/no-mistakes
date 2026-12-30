//! Per-function McCabe cyclomatic complexity walk over a `syn` Rust AST.

mod report;
mod visit;

pub use report::{
    collect_rust_complexity_report, collect_rust_complexity_report_at, OpaqueMacroOwner,
    RustComplexityReport,
};

use crate::model::{
    callable_fingerprint, disambiguate_duplicate_names, AnonymousNamer, DeclarationSpan,
    FunctionComplexity,
};
use syn::visit::{self as syn_visit, Visit};
use syn::File;
mod names;
use names::{impl_type_name, unwrap_paren_pat};

pub(super) struct Frame {
    pub(super) name: String,
    pub(super) start_line: u32,
    pub(super) end_line: u32,
    pub(super) complexity: u32,
    annotation: Option<u32>,
    pub(super) incomplete: bool,
    span: proc_macro2::Span,
}

struct OpaqueMacro {
    pub(super) error: syn::Error,
    pub(super) owner: Option<(u32, u32)>,
    pub(super) span: (u32, u32),
}

pub(super) struct RustComplexityCollector<'s> {
    pub(super) file: &'s str,
    pub(super) scope_stack: Vec<String>,
    impl_scopes: Vec<(usize, String)>,
    pub(super) anon_namer: AnonymousNamer,
    pub(super) stack: Vec<Frame>,
    pub(super) finished: Vec<(FunctionComplexity, (bool, proc_macro2::Span))>,
    declarations: Vec<DeclarationSpan>,
    opaque_macros: Vec<OpaqueMacro>,
    macro_imports: visit::MacroImports<'s>,
}

impl RustComplexityCollector<'_> {
    pub(super) fn bump(&mut self) {
        if let Some(top) = self.stack.last_mut() {
            top.complexity = top.complexity.saturating_add(1);
        }
    }

    pub(super) fn next_anonymous_name(&mut self, kind: &'static str) -> String {
        self.anon_namer.next(&self.scope_stack, kind)
    }

    pub(super) fn scoped_name(&self, local: &str) -> String {
        if self.scope_stack.is_empty() {
            local.to_string()
        } else {
            format!("{}::{local}", self.scope_stack.join("::"))
        }
    }

    // Coverage distinguishes qualified receivers without renaming complexity symbols.
    fn declaration_name(&self, local: &str, metric_name: &str) -> String {
        if self.impl_scopes.is_empty() {
            return metric_name.to_owned();
        }
        let mut scope = self.scope_stack.clone();
        for (index, name) in &self.impl_scopes {
            scope[*index].clone_from(name);
        }
        scope.push(local.to_owned());
        scope.join("::")
    }

    pub(super) fn enter_span(&mut self, name: String, span: proc_macro2::Span) {
        self.stack.push(Frame {
            name,
            start_line: span.start().line as u32,
            end_line: span.end().line as u32,
            complexity: 1,
            annotation: None,
            incomplete: false,
            span,
        });
    }

    pub(super) fn enter_fn_block(
        &mut self,
        span: proc_macro2::Span,
        attrs: &[syn::Attribute],
        sig: &syn::Signature,
        block: &syn::Block,
    ) {
        let local = sig.ident.to_string();
        let name = self.scoped_name(&local);
        let start_line = sig.fn_token.span.start().line as u32;
        self.declarations.push(DeclarationSpan {
            name: self.declaration_name(&local, &name),
            start_line,
            end_line: span.end().line as u32,
        });
        self.scope_stack.push(local);
        self.with_isolated_frame(|this| syn_visit::visit_signature(this, sig));
        self.enter_span(name, span);
        if let Some(frame) = self.stack.last_mut() {
            frame.start_line = start_line;
            frame.annotation = attrs
                .iter()
                .find(|a| {
                    // syn lowers /// comments to #[doc = "..."]. Keep #[doc(hidden)].
                    matches!(a.style, syn::AttrStyle::Outer)
                        && !matches!(&a.meta, syn::Meta::NameValue(v) if v.path.is_ident("doc"))
                })
                .map(|a| a.pound_token.span.start().line as u32);
        }
        self.visit_block(block);
        self.exit();
        self.scope_stack.pop();
    }

    pub(super) fn exit(&mut self) {
        let frame = self.stack.pop().expect("balanced complexity frame");
        self.finished.push((
            FunctionComplexity {
                file: self.file.to_string(),
                name: frame.name,
                alternate_lines: [frame.annotation, None],
                start_line: frame.start_line,
                end_line: frame.end_line,
                complexity: frame.complexity,
            },
            (frame.incomplete, frame.span),
        ));
    }

    pub(super) fn with_isolated_frame(&mut self, walk_body: impl FnOnce(&mut Self)) {
        let saved = std::mem::take(&mut self.stack);
        walk_body(self);
        self.stack = saved;
    }
}

/// Parses Rust source with `syn` and collects per-function cyclomatic complexity.
pub fn collect_rust_complexity(source: &str, file: &str) -> syn::Result<Vec<FunctionComplexity>> {
    let ast = syn::parse_file(source)?;
    collect_rust_complexity_from_file(&ast, file)
}

/// Collects per-function cyclomatic complexity from an already-parsed `syn::File`.
pub fn collect_rust_complexity_from_file(
    ast: &File,
    file: &str,
) -> syn::Result<Vec<FunctionComplexity>> {
    let (functions, _, opaque_macros) = collect(ast, file, None);
    match opaque_macros.into_iter().next() {
        Some(diagnostic) => Err(diagnostic.error),
        None => Ok(functions),
    }
}

fn collect<'a>(
    ast: &File,
    file: &'a str,
    modules: Option<(&std::path::Path, visit::ModuleReader<'a>)>,
) -> (
    Vec<FunctionComplexity>,
    Vec<DeclarationSpan>,
    Vec<OpaqueMacro>,
) {
    let mut collector = RustComplexityCollector {
        file,
        scope_stack: Vec::new(),
        impl_scopes: Vec::new(),
        anon_namer: AnonymousNamer::default(),
        stack: Vec::new(),
        finished: Vec::new(),
        declarations: Vec::new(),
        opaque_macros: Vec::new(),
        macro_imports: visit::MacroImports::for_file(ast, modules),
    };
    collector.visit_file(ast);
    collector.finished.sort_by(|(a, _), (b, _)| {
        (a.start_line, a.end_line, &a.name).cmp(&(b.start_line, b.end_line, &b.name))
    });
    disambiguate_duplicate_names(&mut collector.finished, |&(_, span)| {
        callable_fingerprint(&span.source_text().unwrap_or_default())
    });
    let complete = collector
        .finished
        .into_iter()
        .filter_map(|(function, (incomplete, _))| (!incomplete).then_some(function))
        .collect();
    (complete, collector.declarations, collector.opaque_macros)
}
