use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckInputFailure {
    pub file: Option<PathBuf>,
    pub property: Option<String>,
    pub message: String,
}

impl CheckInputFailure {
    pub fn from_error(error: anyhow::Error) -> Self {
        let input = error.downcast_ref::<Self>();
        Self {
            file: input.and_then(|input| input.file.clone()),
            property: input.and_then(|input| input.property.clone()),
            message: format!("{error:#}"),
        }
    }

    pub fn source(file: impl Into<PathBuf>, message: impl Into<String>) -> Self {
        Self {
            file: Some(file.into()),
            property: None,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for CheckInputFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for CheckInputFailure {}
