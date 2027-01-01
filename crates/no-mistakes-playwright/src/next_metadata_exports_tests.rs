use super::next_metadata_exports::generated_exports;
use std::path::Path;

fn exports_for(file: &str, source: &str) -> super::next_metadata_exports::MetadataGeneratedExports {
    let allocator = oxc_allocator::Allocator::default();
    let source_type = oxc_span::SourceType::ts();
    let parsed = oxc_parser::Parser::new(&allocator, source, source_type).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    generated_exports(Path::new(file), &parsed.program, source)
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
        let exports = exports_for("sitemap.ts", source);
        assert_eq!(exports.generate_sitemaps, sitemaps, "{source}");
        assert_eq!(exports.generate_image_metadata, image_metadata, "{source}");
    }
}

#[test]
fn generated_exports_ignore_type_only_and_non_metadata_files() {
    let type_only = exports_for(
        "sitemap.ts",
        "type X = () => []; export type { X as generateSitemaps };",
    );
    assert!(!type_only.generate_sitemaps);
    assert!(!exports_for("page.ts", "export function generateSitemaps() {}").generate_sitemaps);
    assert!(
        !exports_for("icon.png", "export function generateImageMetadata() {}")
            .generate_image_metadata
    );
}
