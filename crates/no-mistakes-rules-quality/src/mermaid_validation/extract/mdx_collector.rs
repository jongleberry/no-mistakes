use pulldown_cmark::CodeBlockKind;
use std::ops::Range;

#[path = "mdx_esm_detect.rs"]
mod mdx_esm_detect;

use super::{delimiter::source_line_start, html_fallback, HtmlFallbackMode, MermaidFenceCollector};

impl MermaidFenceCollector<'_> {
    pub(super) fn advance_mdx_expression_to(&mut self, end: usize) {
        let end = end.min(self.source.len());
        if end > self.mdx_scanned_until {
            // Pulldown-cmark does not understand top-level MDX expressions or
            // ESM. Scan parser gaps so fence-looking text in their multiline
            // JavaScript values is not mistaken for Markdown.
            self.mdx_expression
                .observe_source(&self.source.as_bytes()[self.mdx_scanned_until..end]);
            self.mdx_scanned_until = end;
        }
    }

    pub(super) fn observe_mdx_paragraph(&mut self, range: Range<usize>) {
        if self.html_fallback == HtmlFallbackMode::ClearMdxJsx
            && !self.mdx_scanning_enabled
            && self.list_item_depth == 0
            && self.blockquote_depth == 0
            && mdx_esm_detect::looks_like_clear_mdx_esm(self.source, range.clone())
        {
            self.mdx_scanned_until = self.mdx_scanned_until.max(range.start);
            self.mdx_scanning_enabled = true;
        }
    }

    pub(super) fn observe_mdx_html_block(&mut self, range: Range<usize>) {
        if self.html_fallback == HtmlFallbackMode::ClearMdxJsx && !self.mdx_scanning_enabled {
            // Preserve CommonMark semantics before there is concrete
            // evidence that an omitted-filename document is MDX.
            self.mdx_scanned_until = self.mdx_scanned_until.max(range.start);
            self.mdx_scanning_enabled = true;
        }
        self.advance_mdx_expression_to(range.start);
        let start = range.start.max(self.mdx_scanned_until.min(range.end));
        let extracted =
            html_fallback::extract(self.source, start..range.end, &mut self.mdx_expression);
        self.fences.extend(extracted.fences);
        self.mdx_scanned_until = self
            .mdx_scanned_until
            .max(range.end)
            .max(extracted.consumed_until);
    }

    /// Returns `true` when the code block was consumed as part of an active MDX
    /// expression/ESM region and must not be treated as a Markdown fence.
    pub(super) fn observe_mdx_code_block(
        &mut self,
        kind: &CodeBlockKind<'_>,
        range: Range<usize>,
    ) -> bool {
        if self.recover_overlapping_mdx_code_block(range.clone()) {
            self.mdx_code_block = true;
            return true;
        }
        if !self.mdx_scanning_enabled {
            return false;
        }
        if self.blockquote_depth > 0 && matches!(kind, CodeBlockKind::Fenced(_)) {
            // Resolve a deferred export at the fence marker before its Markdown
            // container prefix can be mistaken for a JavaScript continuation.
            self.advance_mdx_expression_to(source_line_start(self.source, range.start));
            self.mdx_expression
                .resolve_deferred_esm_before_markdown(self.source, range.start);
        }
        self.advance_mdx_expression_to(range.start);
        if matches!(kind, CodeBlockKind::Indented) && self.mdx_expression.is_masking_markdown() {
            // Indented lines inside an open MDX expression or deferred ESM statement
            // remain JavaScript across comments until a continuation resumes or the
            // statement closes; any trailing indented code lines stay skipped.
            let end = range.end.min(self.source.len());
            if end > self.mdx_scanned_until {
                self.mdx_expression.observe_indented_code_while_masking(
                    &self.source.as_bytes()[self.mdx_scanned_until..end],
                );
                self.mdx_scanned_until = end;
            }
            return true;
        }
        self.mdx_expression
            .resolve_deferred_esm_before_markdown(self.source, range.start);
        self.mdx_code_block = true;
        self.mdx_scanned_until = self.mdx_scanned_until.max(range.end);
        false
    }

    pub(super) fn observe_mdx_code_span(&mut self, range: Range<usize>) {
        self.advance_mdx_expression_to(range.start);
        if !self.mdx_expression.is_masking_markdown() || self.mdx_expression.is_esm_line_complete()
        {
            self.mdx_scanned_until = self.mdx_scanned_until.max(range.end);
        }
    }

    pub(super) fn recover_overlapping_mdx_code_block(&mut self, range: Range<usize>) -> bool {
        if !self.mdx_scanning_enabled || range.start >= self.mdx_scanned_until {
            return false;
        }
        let extracted = html_fallback::extract(
            self.source,
            self.mdx_scanned_until..range.end,
            &mut self.mdx_expression,
        );
        self.fences.extend(extracted.fences);
        self.mdx_scanned_until = range.end.max(extracted.consumed_until);
        true
    }
}
