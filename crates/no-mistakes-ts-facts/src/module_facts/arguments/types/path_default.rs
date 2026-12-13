use super::PathOrigin;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PathDefault {
    /// Set on first forwarding so wrappers cannot move a module-relative default.
    pub defining_file: Option<std::path::PathBuf>,
    pub value: Box<PathOrigin>,
    pub nullish: bool,
}
