use super::{DynamoFileFacts, DynamoLanguage, RustClientContext, RustCollector};
use std::cell::OnceCell;
use syn::visit::Visit;

/// A file-local parse shared by distinct wrapper projections on one worker.
pub struct RustSource<'a> {
    rel_path: &'a str,
    source: &'a str,
    parsed: OnceCell<syn::Result<syn::File>>,
}

impl<'a> RustSource<'a> {
    pub fn new(rel_path: &'a str, source: &'a str) -> Self {
        Self {
            rel_path,
            source,
            parsed: OnceCell::new(),
        }
    }

    pub fn facts(&self, custom_wrappers: &[String], on_parse: impl FnOnce()) -> DynamoFileFacts {
        let (rel_path, source) = (self.rel_path, self.source);
        if !source.contains("aws_sdk_dynamodb")
            && !(source.contains("send")
                && ["table_name", "scan", "query", "_item"]
                    .iter()
                    .any(|hint| source.contains(hint)))
            && !custom_wrappers.iter().any(|w| source.contains(w.as_str()))
        {
            return DynamoFileFacts {
                file: rel_path.to_owned(),
                language: DynamoLanguage::Rust,
                operations: Vec::new(),
                unresolved_send_lines: Vec::new(),
                parse_error: None,
            };
        }
        let Ok(file) = self.parsed.get_or_init(|| {
            on_parse();
            syn::parse_file(source)
        }) else {
            return DynamoFileFacts {
                file: rel_path.to_owned(),
                language: DynamoLanguage::Rust,
                operations: Vec::new(),
                unresolved_send_lines: Vec::new(),
                parse_error: Some(format!("failed to parse Rust source {rel_path}")),
            };
        };
        let client_ctx = RustClientContext::from_file(file);
        let mut collector = RustCollector::new(rel_path, source, custom_wrappers, client_ctx);
        collector.flow.visit_file(file);
        collector.visit_file(file);
        DynamoFileFacts {
            file: rel_path.to_owned(),
            language: DynamoLanguage::Rust,
            operations: collector.operations,
            unresolved_send_lines: collector.unresolved_send_lines,
            parse_error: None,
        }
    }
}

/// Extract normalized DynamoDB operation facts from one Rust source file.
pub fn extract_rust_file_facts(
    rel_path: &str,
    source: &str,
    custom_wrappers: &[String],
) -> DynamoFileFacts {
    RustSource::new(rel_path, source).facts(custom_wrappers, || {})
}
