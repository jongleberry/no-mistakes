use super::next_metadata_exports::generated_exports;

fn exports_for(source: &str) -> super::next_metadata_exports::MetadataGeneratedExports {
    let allocator = oxc_allocator::Allocator::default();
    let source_type = oxc_span::SourceType::ts();
    let parsed = oxc_parser::Parser::new(&allocator, source, source_type).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    generated_exports(&parsed.program, source, None)
}

#[test]
fn generated_exports_cover_direct_variable_list_and_reexport_forms() {
    for (source, sitemaps, image_metadata) in [
        ("export function generateSitemaps() {}", true, false),
        (
            "export const generateImageMetadata = () => [];",
            false,
            true,
        ),
        (
            "const local = () => []; export { local as generateSitemaps };",
            true,
            false,
        ),
        (
            "export { generateImageMetadata } from './images';",
            false,
            true,
        ),
        ("exports.generateSitemaps = () => [];", true, false),
        (
            "module.exports = { generateImageMetadata: () => [] };",
            false,
            true,
        ),
    ] {
        let exports = exports_for(source);
        assert_eq!(exports.generate_sitemaps, sitemaps, "{source}");
        assert_eq!(exports.generate_image_metadata, image_metadata, "{source}");
    }
}

#[test]
fn generated_exports_keep_only_plain_runtime_stars() {
    let type_only = exports_for("type X = () => []; export type { X as generateSitemaps };");
    assert!(!type_only.generate_sitemaps);
    let exports = exports_for(
        "export * from './runtime'; export type * from './types'; export * as ns from './ns';",
    );
    assert_eq!(&*exports.stars, &["./runtime"]);
}
