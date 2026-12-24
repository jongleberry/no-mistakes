//! tree-sitter-c-sharp 0.25 hides inactive conditional branches inside opaque
//! `preproc_else` extras, so no parser API can enumerate their directives or
//! members. Directive lines are blanked byte-for-byte and the union of every
//! branch is parsed; tree-sitter literals and comments still decide which
//! directive-shaped lines are real. When the branch union is not one valid C#
//! syntax tree, the original tree is used instead and inactive branches stay
//! opaque rather than making the whole file invalid.

use std::borrow::Cow;
use tree_sitter::Parser;

pub use tree_sitter_c_sharp::{LANGUAGE, NODE_TYPES};

mod conditional_access;
mod conditions;
mod groups;
mod literals;

pub use conditional_access::{conditional_access_context, ConditionalAccessContext};

use conditions::{close_current, directive, lines, simple_condition, Frame, Region};
use literals::{blank, literal_ranges};

pub struct ConditionalSource<'a> {
    pub source: Cow<'a, str>,
    input: &'a str,
    regions: Vec<Region>,
    local_symbols: bool,
}

impl ConditionalSource<'_> {
    pub fn has_local_symbols(&self) -> bool {
        self.local_symbols
    }

    pub fn guards_at(&self, byte: usize) -> Vec<(String, bool)> {
        self.regions
            .iter()
            .filter(|region| region.range.contains(&byte))
            .min_by_key(|region| region.range.len())
            .map(|region| region.conditions.clone())
            .unwrap_or_default()
    }

    pub fn conditional_ranges(&self) -> Vec<std::ops::Range<usize>> {
        self.regions
            .iter()
            .map(|region| region.range.clone())
            .collect()
    }
}

pub fn parse_union(source: &str) -> Option<tree_sitter::Tree> {
    let conditional = analyze(source);
    parse_conditional(&conditional)
}

pub fn parse_conditional(conditional: &ConditionalSource<'_>) -> Option<tree_sitter::Tree> {
    let union = parse_text(conditional.source.as_ref())?;
    if !union.root_node().has_error() {
        return Some(union);
    }
    parse_text(conditional.input)
}

fn parse_text(source: &str) -> Option<tree_sitter::Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("compatible C# grammar");
    parser.parse(source, None)
}

pub fn analyze(source: &str) -> ConditionalSource<'_> {
    if !has_conditional_candidate(source) {
        return ConditionalSource {
            source: Cow::Borrowed(source),
            input: source,
            regions: Vec::new(),
            local_symbols: false,
        };
    }
    let literal_ranges = literal_ranges(source);
    let mut bytes = source.as_bytes().to_vec();
    let mut regions = Vec::new();
    let mut stack: Vec<Frame> = Vec::new();
    let mut changed = false;
    let mut local_symbols = false;
    let mut next_group = 0usize;

    for (line_start, line) in lines(source) {
        let line_end = line_start + line.len();
        let Some((kind, expression)) = directive(line, line_start, &literal_ranges) else {
            continue;
        };
        blank(&mut bytes[line_start..line_end]);
        changed = true;
        local_symbols |= matches!(kind, "define" | "undef");
        match kind {
            "if" => {
                open_if(&mut stack, &expression, line_end, next_group);
                next_group += 1;
            }
            "elif" | "else" => open_alternative(
                &mut stack,
                kind,
                &expression,
                line_start,
                line_end,
                &mut regions,
            ),
            "endif" => {
                if let Some(mut frame) = stack.pop() {
                    close_current(&mut frame, line_start, &mut regions);
                }
            }
            _ => {}
        }
    }
    while let Some(mut frame) = stack.pop() {
        close_current(&mut frame, source.len(), &mut regions);
    }

    ConditionalSource {
        input: source,
        source: if changed {
            Cow::Owned(String::from_utf8(bytes).expect("directive mask preserves UTF-8"))
        } else {
            Cow::Borrowed(source)
        },
        regions,
        local_symbols,
    }
}

fn open_if(stack: &mut Vec<Frame>, expression: &str, line_end: usize, group: usize) {
    let inherited = stack
        .last()
        .and_then(|frame| frame.current.as_ref())
        .map(|region| region.conditions.clone())
        .unwrap_or_default();
    let condition = simple_condition(expression, true);
    let mut branch_conditions = inherited.clone();
    branch_conditions.push(condition.clone());
    stack.push(Frame {
        group,
        inherited,
        prior: vec![condition],
        current: Some(Region {
            range: line_end..line_end,
            conditions: branch_conditions,
            group,
        }),
    });
}

fn open_alternative(
    stack: &mut [Frame],
    kind: &str,
    expression: &str,
    line_start: usize,
    line_end: usize,
    regions: &mut Vec<Region>,
) {
    let Some(frame) = stack.last_mut() else {
        return;
    };
    close_current(frame, line_start, regions);
    let group = frame.group;
    let mut branch_conditions = frame.inherited.clone();
    branch_conditions.extend(
        frame
            .prior
            .iter()
            .map(|(name, positive)| (name.clone(), !positive)),
    );
    if kind == "elif" {
        let condition = simple_condition(expression, true);
        branch_conditions.push(condition.clone());
        frame.prior.push(condition);
    }
    frame.current = Some(Region {
        range: line_end..line_end,
        conditions: branch_conditions,
        group,
    });
}

fn has_conditional_candidate(source: &str) -> bool {
    ["#if", "#elif", "#else", "#endif", "#define", "#undef"]
        .iter()
        .any(|needle| source.contains(needle))
}

#[cfg(test)]
mod tests;
