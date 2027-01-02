//! A single nominal declaration or extension, before resolving its bases.
#[derive(Clone, Debug, Default)]
pub(crate) struct TypePart {
    pub identity: String,
    pub bases: Vec<String>,
    pub members: Vec<String>,
    pub stored: Vec<String>,
    pub contract: bool,
    pub extension: bool,
}
