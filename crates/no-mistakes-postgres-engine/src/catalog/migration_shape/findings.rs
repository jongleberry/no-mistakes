use super::{RuleFinding, SchemaCatalog, SchemaProvenance};

impl SchemaCatalog {
    pub fn migration_anchor(&self) -> Option<&SchemaProvenance> {
        self.locations.shape.first.as_ref()
    }

    pub fn migration_object_location(&self, object: &str) -> Option<&SchemaProvenance> {
        self.locations.shape.objects.get(object)
    }

    /// `custom` is the configured text, which may already stand in front of `path`.
    pub fn locate_shape_findings(
        &self,
        findings: &mut Vec<RuleFinding>,
        custom: &str,
        path: &str,
        matches: impl Fn(&str) -> bool,
    ) {
        findings.retain_mut(|finding| {
            if finding.file != path {
                return true;
            }
            let Some(origin) = finding
                .target
                .as_deref()
                .and_then(|object| self.migration_object_location(object))
            else {
                return true;
            };
            if !matches(&origin.file) {
                return false;
            }
            let (custom, generated) = match finding.message.strip_prefix(custom) {
                Some(generated) => (custom, generated),
                None => ("", finding.message.as_str()),
            };
            if let Some(message) = generated.strip_prefix(path) {
                finding.message = format!("{custom}{}{message}", origin.file);
            }
            finding.file.clone_from(&origin.file);
            finding.line = origin.line;
            true
        });
    }
}
