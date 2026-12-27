mod iterators;
mod python;
mod rust;
mod tree;
pub use tree::project_go_directory;

#[derive(Default)]
pub(super) struct Scan {
    pub(super) loops: Vec<LoopCall>,
    /// Constructing an iterator does not run its body.
    pub(super) generators: std::collections::HashSet<String>,
    /// Async functions defer execution until awaited.
    pub(super) async_functions: std::collections::HashSet<String>,
    pub(super) functions: Vec<String>,
    pub(super) body_calls: Vec<(String, Target)>,
    /// Parameter and enclosing-parameter names for each function, in source order.
    pub(super) shadows: Vec<(String, Vec<String>)>,
    pub(super) unparseable: bool,
}

/// The spelling used to match effects may differ from the callee shown
/// in reports and used by allowances.
#[derive(Clone)]
pub(super) struct Target {
    pub(super) name: String,
    pub(super) origin: Origin,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    Named,
    Imported,
    StandardLibrary,
}

impl Target {
    fn imported(path: &str) -> Self {
        Self {
            name: path.to_owned(),
            origin: Origin::Imported,
        }
    }

    fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            origin: Origin::Named,
        }
    }
}

pub(super) struct LoopCall {
    pub(super) resolved: Option<Target>,
    pub(super) line: u32,
    pub(super) callee: String,
    pub(super) construct: &'static str,
    pub(super) function: String,
    pub(super) awaited: bool,
    pub(super) shadowed: bool,
}

pub(super) fn scan(source: &str, extension: &str) -> Scan {
    match extension {
        "py" => python::scan(source),
        "rs" => rust::scan(source),
        _ => tree::scan(source, extension),
    }
}

pub(super) fn split_separator(callee: &str) -> Option<(&str, &str)> {
    let (index, width) = [
        (callee.rfind('.'), 1),
        (callee.rfind('\\'), 1),
        (callee.rfind("::"), 2),
        (callee.rfind("->"), 2),
    ]
    .into_iter()
    .filter_map(|(index, width)| Some((index?, width)))
    .max_by_key(|&(index, _)| index)?;
    Some((&callee[..index], &callee[index + width..]))
}

pub(super) fn display_name(name: &str) -> &str {
    name.split_once('\0').map_or(name, |(name, _)| name)
}
