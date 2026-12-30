use markdown::mdast::{AttributeContent, AttributeValue, Node, Stop};
use oxc_allocator::Allocator;
use oxc_ast::ast::{Expression, ImportExpression};
use oxc_ast_visit::walk;
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, SourceType};
use std::path::Path;

pub(super) fn collect_node(
    node: &Node,
    path: &Path,
    source: &str,
    bytes: &mut [u8],
    gap: &mut Option<String>,
) {
    match node {
        Node::MdxjsEsm(esm) => {
            if let Some(pos) = &esm.position {
                let start = pos.start.offset.min(bytes.len());
                let end = pos.end.offset.min(bytes.len());
                bytes[start..end].copy_from_slice(&source.as_bytes()[start..end]);
                super::script::terminate_block(bytes, end);
            }
        }
        Node::MdxFlowExpression(expr) => {
            inspect_expression(path, &expr.value, &expr.stops, false, (source, bytes, gap));
        }
        Node::MdxTextExpression(expr) => {
            inspect_expression(path, &expr.value, &expr.stops, false, (source, bytes, gap));
        }
        Node::MdxJsxFlowElement(el) => {
            inspect_attrs(path, &el.attributes, source, bytes, gap);
            for child in &el.children {
                collect_node(child, path, source, bytes, gap);
            }
        }
        Node::MdxJsxTextElement(el) => {
            inspect_attrs(path, &el.attributes, source, bytes, gap);
            for child in &el.children {
                collect_node(child, path, source, bytes, gap);
            }
        }
        _ => {
            if let Some(children) = node.children() {
                for child in children {
                    collect_node(child, path, source, bytes, gap);
                }
            }
        }
    }
}

fn inspect_attrs(
    path: &Path,
    attrs: &[AttributeContent],
    source: &str,
    bytes: &mut [u8],
    gap: &mut Option<String>,
) {
    for attr in attrs {
        match attr {
            AttributeContent::Property(prop) => {
                if let Some(AttributeValue::Expression(expr)) = &prop.value {
                    inspect_expression(path, &expr.value, &expr.stops, false, (source, bytes, gap));
                }
            }
            AttributeContent::Expression(expr) => {
                inspect_expression(path, &expr.value, &expr.stops, true, (source, bytes, gap));
            }
        }
    }
}

fn inspect_expression(
    path: &Path,
    value: &str,
    stops: &[Stop],
    is_spread: bool,
    (source, bytes, gap): (&str, &mut [u8], &mut Option<String>),
) {
    if !value.contains("import") {
        return;
    }
    let (wrapped, prefix) = if is_spread {
        (format!("({{\n{value}\n}})"), 3usize)
    } else {
        (format!("(\n{value}\n)"), 2usize)
    };
    let allocator = Allocator::default();
    let parsed = crate::ast::parse(path, &allocator, &wrapped, SourceType::tsx());
    if !parsed.diagnostics.is_empty() {
        let raw_alloc = Allocator::default();
        let raw = crate::ast::parse(path, &raw_alloc, value, SourceType::tsx());
        if raw.diagnostics.is_empty() && raw.program.body.is_empty() {
            return;
        }
        gap.get_or_insert_with(|| "failed to parse MDX expression containing import".into());
        return;
    }
    let mut visitor = ImportVisitor {
        copied_until: 0,
        value_len: value.len(),
        prefix,
        stops,
        source: source.as_bytes(),
        bytes,
        gap,
    };
    visitor.visit_program(&parsed.program);
}

struct ImportVisitor<'a> {
    copied_until: usize,
    value_len: usize,
    prefix: usize,
    stops: &'a [Stop],
    source: &'a [u8],
    bytes: &'a mut [u8],
    gap: &'a mut Option<String>,
}

impl ImportVisitor<'_> {
    fn copy_span(&mut self, rel_start: usize, rel_end: usize) {
        if rel_start >= rel_end || self.stops.is_empty() {
            return;
        }
        let mut last_abs_end = None;
        for (idx, stop) in self.stops.iter().enumerate() {
            let seg_rel_start = stop.0;
            let seg_abs_start = stop.1;
            let next_rel_start = self
                .stops
                .get(idx + 1)
                .map_or(self.value_len, |next| next.0);
            let copy_rel_start = rel_start.max(seg_rel_start);
            let copy_rel_end = rel_end.min(next_rel_start);
            if copy_rel_start >= copy_rel_end {
                continue;
            }
            let abs_start = seg_abs_start + (copy_rel_start - seg_rel_start);
            let abs_end = (seg_abs_start + (copy_rel_end - seg_rel_start)).min(self.bytes.len());
            if abs_start < abs_end {
                self.bytes[abs_start..abs_end].copy_from_slice(&self.source[abs_start..abs_end]);
                last_abs_end = Some(abs_end);
            }
        }
        if let Some(end) = last_abs_end {
            if self.bytes.get(end) == Some(&b' ') {
                self.bytes[end] = b';';
            }
        }
    }
}

fn is_static_specifier(expr: &Expression<'_>) -> bool {
    match expr {
        Expression::StringLiteral(_) => true,
        Expression::TemplateLiteral(tpl) => tpl.is_no_substitution_template(),
        _ => false,
    }
}

impl<'a> Visit<'a> for ImportVisitor<'_> {
    fn visit_import_expression(&mut self, expr: &ImportExpression<'a>) {
        if is_static_specifier(&expr.source) {
            let span = expr.span();
            let rel_start = (span.start as usize).saturating_sub(self.prefix);
            let rel_end = (span.end as usize)
                .saturating_sub(self.prefix)
                .min(self.value_len);
            // A literal outer import already copied its options. Still visit
            // nested imports to report non-literal specifiers.
            if rel_start >= self.copied_until {
                self.copy_span(rel_start, rel_end);
                self.copied_until = rel_end;
            }
        } else {
            self.gap.get_or_insert_with(|| {
                "dynamic import with non-literal specifier in MDX expression".into()
            });
        }
        walk::walk_import_expression(self, expr);
    }
}
