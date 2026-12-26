use std::path::PathBuf;

/// Where one rule application is declared: its config file and its position
/// among the enabled applications of that rule in the file.
#[derive(Clone, Debug)]
pub struct ApplicationOrigin {
    pub file: PathBuf,
    pub ordinal: usize,
    pub name: Option<String>,
    /// False for an enabled row with no effective target: it is not in
    /// `rule_applications`, but it still holds a position and a base match.
    pub targeted: bool,
}
