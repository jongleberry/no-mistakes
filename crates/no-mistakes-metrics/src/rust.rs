//! Per-function McCabe cyclomatic complexity walk over a `syn` Rust AST.

mod visit;

use crate::model::{
    callable_fingerprint, disambiguate_duplicate_names, AnonymousNamer, FunctionComplexity,
};
use syn::visit::{self as syn_visit, Visit};
use syn::{File, Pat, Type};

pub(super) struct Frame {
    pub(super) name: String,
    pub(super) start_line: u32,
    pub(super) end_line: u32,
    pub(super) complexity: u32,
    pub(super) incomplete: bool,
    span: proc_macro2::Span,
}

struct OpaqueMacro {
    error: syn::Error,
    owner: Option<(u32, u32)>,
}

pub(super) struct RustComplexityCollector<'s> {
    pub(super) file: &'s str,
    pub(super) scope_stack: Vec<String>,
    pub(super) anon_namer: AnonymousNamer,
    pub(super) stack: Vec<Frame>,
    pub(super) finished: Vec<(FunctionComplexity, (bool, proc_macro2::Span))>,
    opaque_macros: Vec<OpaqueMacro>,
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

    pub(super) fn enter_span(&mut self, name: String, span: proc_macro2::Span) {
        self.stack.push(Frame {
            name,
            start_line: span.start().line as u32,
            end_line: span.end().line as u32,
            complexity: 1,
            incomplete: false,
            span,
        });
    }

    pub(super) fn enter_fn_block(
        &mut self,
        local: String,
        span: proc_macro2::Span,
        sig: &syn::Signature,
        block: &syn::Block,
    ) {
        let name = self.scoped_name(&local);
        self.scope_stack.push(local);
        self.with_isolated_frame(|this| syn_visit::visit_signature(this, sig));
        self.enter_span(name, span);
        if let Some(frame) = self.stack.last_mut() {
            frame.start_line = sig.fn_token.span.start().line as u32;
        }
        syn_visit::visit_block(self, block);
        self.exit();
        self.scope_stack.pop();
    }

    pub(super) fn exit(&mut self) {
        let frame = self.stack.pop().expect("balanced complexity frame");
        self.finished.push((
            FunctionComplexity {
                file: self.file.to_string(),
                name: frame.name,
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

pub(super) fn unwrap_paren_pat(mut pat: &Pat) -> &Pat {
    while let Pat::Paren(inner) = pat {
        pat = inner.pat.as_ref();
    }
    pat
}

pub(super) fn impl_type_name(ty: &Type) -> String {
    match ty {
        Type::Path(p) => p
            .path
            .segments
            .last()
            .map_or_else(|| "impl".into(), |s| s.ident.to_string()),
        Type::Reference(r) => impl_type_name(&r.elem),
        _ => "impl".to_string(),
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
    let (functions, opaque_macros) = collect(ast, file);
    match opaque_macros.into_iter().next() {
        Some(diagnostic) => Err(diagnostic.error),
        None => Ok(functions),
    }
}

/// Complete function scores and the source locations of opaque macro invocations.
#[derive(Clone)]
pub struct RustComplexityReport {
    pub functions: Vec<FunctionComplexity>,
    pub opaque_macro_locations: Vec<(usize, usize)>,
    /// Macro invocation lines and their enclosing callable spans, when known.
    pub opaque_macro_owners: Vec<OpaqueMacroOwner>,
}

/// The invocation line and optional enclosing callable span.
pub type OpaqueMacroOwner = (usize, Option<(u32, u32)>);

pub fn collect_rust_complexity_report(
    source: &str,
    file: &str,
) -> syn::Result<RustComplexityReport> {
    let (functions, errors) = collect(&syn::parse_file(source)?, file);
    let opaque_macro_owners = errors
        .iter()
        .map(|diagnostic| (diagnostic.error.span().start().line, diagnostic.owner))
        .collect();
    let mut opaque_macro_locations = errors
        .into_iter()
        .map(|diagnostic| {
            let start = diagnostic.error.span().start();
            (start.line, start.column + 1)
        })
        .collect::<Vec<_>>();
    opaque_macro_locations.sort_unstable();
    opaque_macro_locations.dedup();
    Ok(RustComplexityReport {
        functions,
        opaque_macro_locations,
        opaque_macro_owners,
    })
}

fn collect(ast: &File, file: &str) -> (Vec<FunctionComplexity>, Vec<OpaqueMacro>) {
    let mut collector = RustComplexityCollector {
        file,
        scope_stack: Vec::new(),
        anon_namer: AnonymousNamer::default(),
        stack: Vec::new(),
        finished: Vec::new(),
        opaque_macros: Vec::new(),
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
    (complete, collector.opaque_macros)
}
