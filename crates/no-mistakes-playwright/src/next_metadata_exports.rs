use no_mistakes_ts_analysis::ts_symbols::{
    extract_planned_symbols, find_runtime_export, runtime_star_sources, FileSymbols,
};
use oxc_ast::ast::{Program, Statement};

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MetadataGeneratedExports {
    pub stars: Box<[String]>,
    pub generate_sitemaps: bool,
    pub generate_image_metadata: bool,
}

impl MetadataGeneratedExports {
    pub fn has(&self, export: &str) -> bool {
        match export {
            "generateSitemaps" => self.generate_sitemaps,
            "generateImageMetadata" => self.generate_image_metadata,
            _ => false,
        }
    }
}

/// Any module can be a star target. Keep only runtime stars and generator
/// names, reusing the symbol pass when the request already needs it.
pub fn generated_exports(
    program: &Program<'_>,
    source: &str,
    planned: Option<&FileSymbols>,
) -> MetadataGeneratedExports {
    let extracted;
    let symbols = if let Some(symbols) = planned {
        symbols
    } else {
        // Escaped identifiers can spell a generator without its literal name.
        if !source.contains("generateSitemaps")
            && !source.contains("generateImageMetadata")
            && !source.contains(r"\u")
            && !program
                .body
                .iter()
                .any(|stmt| matches!(stmt, Statement::ExportAllDeclaration(_)))
        {
            return MetadataGeneratedExports::default();
        }
        extracted = extract_planned_symbols(program, source, false);
        &extracted
    };
    MetadataGeneratedExports {
        stars: runtime_star_sources(symbols).map(str::to_owned).collect(),
        generate_sitemaps: find_runtime_export(symbols, "generateSitemaps").is_some(),
        generate_image_metadata: find_runtime_export(symbols, "generateImageMetadata").is_some(),
    }
}
