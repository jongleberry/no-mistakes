use std::path::Path;

use crate::next_metadata_classification::classify;

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub struct MetadataGeneratedExports {
    pub generate_sitemaps: bool,
    pub generate_image_metadata: bool,
}

impl MetadataGeneratedExports {
    pub fn has(self, export: &str) -> bool {
        match export {
            "generateSitemaps" => self.generate_sitemaps,
            "generateImageMetadata" => self.generate_image_metadata,
            _ => false,
        }
    }
}

/// Project the runtime-generated metadata exports declared directly by a
/// metadata module. The filename gate keeps this at zero AST cost for ordinary
/// source files; callers still decide whether the file belongs to an app tree.
pub fn generated_exports(
    path: &Path,
    program: &oxc_ast::ast::Program<'_>,
    source: &str,
) -> MetadataGeneratedExports {
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return MetadataGeneratedExports::default();
    };
    if !classify(file_name).is_some_and(|metadata| metadata.dynamic) {
        return MetadataGeneratedExports::default();
    }
    let symbols =
        no_mistakes_ts_analysis::ts_symbols::extract_symbols_from_program(program, source);
    MetadataGeneratedExports {
        generate_sitemaps: no_mistakes_ts_analysis::ts_symbols::find_runtime_export(
            &symbols,
            "generateSitemaps",
        )
        .is_some(),
        generate_image_metadata: no_mistakes_ts_analysis::ts_symbols::find_runtime_export(
            &symbols,
            "generateImageMetadata",
        )
        .is_some(),
    }
}
