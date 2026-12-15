#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteSite {
    pub start: u32,
    pub line: u32,
    pub kind: RouteKind,
    pub detail: String,
}
pub fn line_in(source: &str, offset: u32) -> u32 {
    crate::syntax_helpers::byte_offset_to_line(source, offset as usize)
}
impl RouteSite {
    pub fn at(source: &str, start: u32, kind: RouteKind, detail: impl Into<String>) -> Self {
        Self {
            start,
            line: line_in(source, start),
            kind,
            detail: detail.into(),
        }
    }
}
/// Why a route into a parameter root cannot be enumerated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteKind {
    Namespace,
    Default,
    Dynamic,
    Require,
    ViMock,
    ViImport,
    NonDirect,
}
