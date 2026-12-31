#[derive(Debug, Clone, Default)]
pub enum ModuleExtensions {
    #[default]
    Inherit,
    Known(Vec<String>),
    Unknown,
}
