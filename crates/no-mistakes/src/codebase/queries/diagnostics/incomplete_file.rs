#[derive(Debug, PartialEq, Eq, Clone, Serialize)]
struct QueryIncompleteFile {
    file: String,
    reason: Reason,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<u32>,
}

impl QueryIncompleteFile {
    fn new(file: String, reason: Reason, message: String) -> Self {
        Self {
            file,
            reason,
            message,
            line: None,
        }
    }
}
