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
    calls: bool,
) {
    let mut inspect = |value: &str, stops: &[Stop], spread| {
        inspect_expression(path, value, stops, spread, (source, bytes, gap, calls));
    };
    let attributes = match node {
        Node::MdxJsxFlowElement(el) => Some(&el.attributes),
        Node::MdxJsxTextElement(el) => Some(&el.attributes),
        _ => None,
    };
    for attr in attributes.into_iter().flatten() {
        match attr {
            AttributeContent::Property(prop) => {
                if let Some(AttributeValue::Expression(expr)) = &prop.value {
                    inspect(&expr.value, &expr.stops, false);
                }
            }
            AttributeContent::Expression(expr) => inspect(&expr.value, &expr.stops, true),
        }
    }
    match node {
        Node::MdxFlowExpression(expr) => inspect(&expr.value, &expr.stops, false),
        Node::MdxTextExpression(expr) => inspect(&expr.value, &expr.stops, false),
        Node::MdxjsEsm(esm) => {
            if let Some(pos) = &esm.position {
                let start = pos.start.offset.min(bytes.len());
                let end = pos.end.offset.min(bytes.len());
                bytes[start..end].copy_from_slice(&source.as_bytes()[start..end]);
                super::script::terminate_block(bytes, end);
            }
        }
        _ => {
            for child in node.children().into_iter().flatten() {
                collect_node(child, path, source, bytes, gap, calls);
            }
        }
    }
}

fn inspect_expression(
    path: &Path,
    value: &str,
    stops: &[Stop],
    is_spread: bool,
    (source, bytes, gap, calls): (&str, &mut [u8], &mut Option<String>, bool),
) {
    if !calls && !value.contains("import") {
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
        gap.get_or_insert_with(|| {
            if calls {
                "failed to parse MDX expression".into()
            } else {
                "failed to parse MDX expression containing import".into()
            }
        });
        return;
    }
    let mut visitor = ImportVisitor {
        copied_until: 0,
        expression_start: None,
        value_len: value.len(),
        prefix,
        stops,
        source: source.as_bytes(),
        bytes,
        gap,
    };
    // Keep lexical scopes and argument offsets intact, including nested calls.
    if calls {
        let start = if is_spread {
            value.find("...").map_or(0, |i| i + 3)
        } else {
            0
        };
        visitor.expression_start = Some(prefix + value.len() - value[start..].trim_start().len());
        visitor.copy_span(start, value.len());
        visitor.copied_until = value.len();
    }
    visitor.visit_program(&parsed.program);
}

struct ImportVisitor<'a> {
    copied_until: usize,
    expression_start: Option<usize>,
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
    fn visit_expression(&mut self, expr: &Expression<'a>) {
        // Lift expressions that would become blocks or declarations in statement position.
        if self.expression_start == Some(expr.span().start as usize)
            && matches!(
                expr,
                Expression::ObjectExpression(_)
                    | Expression::FunctionExpression(_)
                    | Expression::ClassExpression(_)
            )
        {
            if let Some(offset) = self.stops.first().and_then(|stop| stop.1.checked_sub(1)) {
                self.bytes[offset] = b'!';
            }
        }
        walk::walk_expression(self, expr);
    }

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
