use super::SqlQualifiedName;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogGuardBinding {
    Qualified,
    SearchPath,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstraintGuard {
    pub relation: Option<SqlQualifiedName>,
    pub catalog_qualified: bool,
}
