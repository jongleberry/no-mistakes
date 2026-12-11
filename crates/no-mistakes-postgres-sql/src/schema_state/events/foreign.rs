#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlSchemaForeignServerChange {
    Create {
        name: String,
        wrapper: String,
        if_not_exists: bool,
    },
    Rename {
        old: String,
        new: String,
        wrapper: bool,
    },
    Drop {
        names: Vec<String>,
        wrappers: bool,
        cascade: bool,
    },
}
