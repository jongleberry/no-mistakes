use super::{RuleFinding, SchemaCatalog, SchemaProvenance};

impl SchemaCatalog {
    pub fn migration_anchor(&self) -> Option<&SchemaProvenance> {
        self.locations.shape.first.as_ref()
    }

    pub fn migration_object_location(&self, object: &str) -> Option<&SchemaProvenance> {
        self.locations.shape.objects.get(object)
    }

    pub fn locate_shape_findings(
        &self,
        findings: &mut Vec<RuleFinding>,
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
            if let Some(message) = finding.message.strip_prefix(path) {
                finding.message = format!("{}{message}", origin.file);
            }
            finding.file.clone_from(&origin.file);
            finding.line = origin.line;
            true
        });
    }
}
