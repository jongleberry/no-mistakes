mod calls;
mod carry;
mod lex;
mod notes;
mod params;
mod prepare;
mod python;
mod rust;
mod statement;
mod syntax;
mod walk;

pub(super) use calls::split_separator;

#[derive(Default)]
pub(super) struct Scan {
    pub(super) loops: Vec<LoopCall>,
    pub(super) functions: Vec<String>,
    pub(super) body_calls: Vec<(String, String)>,
    /// Parameter and enclosing-parameter names for each function, in source order.
    pub(super) shadows: Vec<(String, Vec<String>)>,
    pub(super) unparseable: bool,
}

pub(super) struct LoopCall {
    pub(super) line: u32,
    pub(super) callee: String,
    pub(super) construct: &'static str,
    pub(super) function: String,
}

pub(super) enum Style {
    Brace,
    Block,
}

enum Header {
    Function(String),
    Loop(&'static str),
}

#[derive(Clone)]
enum Frame {
    Function {
        name: String,
        open: usize,
    },
    Loop {
        construct: &'static str,
        open: usize,
        brace_open: Option<usize>,
    },
}

impl Frame {
    fn open(&self) -> usize {
        match self {
            Self::Function { open, .. } | Self::Loop { open, .. } => *open,
        }
    }
}

fn style_for(extension: &str) -> Option<Style> {
    match extension {
        "rb" | "ex" | "exs" => Some(Style::Block),
        "go" | "php" | "java" | "kt" | "dart" | "swift" | "cs" => Some(Style::Brace),
        _ => None,
    }
}

// Python (`ruff_python_parser`) and Rust (`syn`) use real AST parsers. The remaining nine
// languages stay on this temporary line scanner until the follow-up tree-sitter PR (see docs/why.md#parse-with-a-library).
pub(super) fn scan(source: &str, extension: &str) -> Scan {
    match extension {
        "py" => return python::scan(source),
        "rs" => return rust::scan(source),
        _ => {}
    }
    let Some(style) = style_for(extension) else {
        return Scan::default();
    };
    let prepared = prepare::prepare(source, extension);
    match style {
        Style::Brace => walk::scan_brace(&prepared),
        Style::Block => walk::scan_block(&prepared),
    }
}

fn push(
    stack: &mut Vec<Frame>,
    scan: &mut Scan,
    header: Header,
    open: usize,
    brace_open: Option<usize>,
    params: Vec<String>,
) {
    match header {
        Header::Function(name) => {
            let names = with_ancestors(scan, stack, params);
            scan.functions.push(name.clone());
            scan.shadows.push((name.clone(), names));
            stack.push(Frame::Function { name, open });
        }
        Header::Loop(construct) => stack.push(Frame::Loop {
            construct,
            open,
            brace_open,
        }),
    }
}

fn with_ancestors(scan: &Scan, stack: &[Frame], mut params: Vec<String>) -> Vec<String> {
    let Some(outer) = stack.iter().rev().find_map(|frame| match frame {
        Frame::Function { name, .. } => Some(name.as_str()),
        Frame::Loop { .. } => None,
    }) else {
        return params;
    };
    if let Some((_, bound)) = scan.shadows.iter().rev().find(|(name, _)| name == outer) {
        params.extend(bound.iter().cloned());
    }
    params
}

fn pop_to(stack: &mut Vec<Frame>, depth: usize) {
    while stack.last().is_some_and(|frame| frame.open() >= depth) {
        stack.pop();
    }
}

fn step_brace_loops(
    stack: &mut Vec<Frame>,
    depth: &mut usize,
    brace_depth: &mut usize,
    text: &str,
) {
    for ch in text.chars() {
        match ch {
            '{' => *brace_depth += 1,
            '}' => {
                *brace_depth = brace_depth.saturating_sub(1);
                while let Some(Frame::Loop {
                    brace_open: Some(open_brace),
                    open,
                    ..
                }) = stack.last()
                {
                    if *open_brace < *brace_depth {
                        break;
                    }
                    *depth = *open;
                    stack.pop();
                }
            }
            _ => {}
        }
    }
}
