use super::next_metadata::{
    collect_metadata_routes, MetadataExportCheck, MetadataExportUnverified, MetadataRouteOmission,
};
use super::next_metadata_classification::{classify, static_parent_pattern};
use std::path::{Path, PathBuf};

fn paths(files: &[&str]) -> Vec<PathBuf> {
    files.iter().map(PathBuf::from).collect()
}

#[test]
fn classification_accepts_only_single_digit_variants_and_valid_kinds() {
    assert!(classify("icon1.png").is_some());
    assert!(classify("icon10.png").is_none());
    assert!(classify("apple-icon.svg").is_none());
    assert!(classify("opengraph-video.mp4").is_some());
    assert!(classify("opengraph-video.ts").is_none());
    assert!(classify("icon.jsx").is_some());
}

#[test]
fn static_parent_patterns_replace_every_dynamic_shape() {
    assert_eq!(static_parent_pattern("/shop/:slug"), "/shop/-");
    assert_eq!(static_parent_pattern("/shop/*"), "/shop/-");
    assert_eq!(static_parent_pattern("/shop/**"), "/shop/-");
    assert_eq!(
        static_parent_pattern("/shop/partial-[slug]"),
        "/shop/partial--"
    );
    assert_eq!(
        static_parent_pattern("/shop/partial-[[...slug]]-end"),
        "/shop/partial---end"
    );
}

#[test]
fn collector_separates_static_dynamic_hash_and_omitted_routes() {
    let files = paths(&[
        "/repo/app/(shop)/icon.png",
        "/repo/app/(shop)/sitemap.xml",
        "/repo/app/@modal/icon.tsx",
        "/repo/app/shop/[slug]/icon.png",
        "/repo/app/blog/sitemap.ts",
        "/repo/app/alias/icon.ts",
        "/repo/app/nested/robots.ts",
    ]);
    let routes = collect_metadata_routes(Path::new("/repo/app"), &files, |path, export| {
        if path.ends_with("sitemap.ts") && export == "generateSitemaps" {
            MetadataExportCheck::Found
        } else if path.ends_with("alias/icon.ts") && export == "generateImageMetadata" {
            MetadataExportCheck::Unverified(MetadataExportUnverified::UnresolvedStar {
                importer: path.to_path_buf(),
                specifier: "@/lib/icons".to_string(),
            })
        } else {
            MetadataExportCheck::Absent
        }
    });
    let by_file = routes
        .iter()
        .map(|route| (route.file.to_str().unwrap(), route))
        .collect::<std::collections::HashMap<_, _>>();

    assert_eq!(
        by_file["/repo/app/(shop)/icon.png"].path,
        "/icon-12nzgn.png"
    );
    assert_eq!(by_file["/repo/app/(shop)/sitemap.xml"].path, "/sitemap.xml");
    assert_eq!(by_file["/repo/app/@modal/icon.tsx"].path, "/icon-1i33gb");
    assert_eq!(
        by_file["/repo/app/shop/[slug]/icon.png"].path,
        "/shop/-/icon.png"
    );
    assert_eq!(
        by_file["/repo/app/blog/sitemap.ts"].path,
        "/blog/sitemap.xml"
    );
    assert_eq!(
        by_file["/repo/app/blog/sitemap.ts"].omission,
        Some(MetadataRouteOmission::GeneratedExport("generateSitemaps"))
    );
    assert_eq!(
        by_file["/repo/app/alias/icon.ts"].omission,
        Some(MetadataRouteOmission::Unverified(
            MetadataExportUnverified::UnresolvedStar {
                importer: PathBuf::from("/repo/app/alias/icon.ts"),
                specifier: "@/lib/icons".to_string(),
            }
        ))
    );
    assert!(!by_file.contains_key("/repo/app/nested/robots.ts"));
}

#[test]
fn collector_accepts_unnormalized_file_paths() {
    let files = paths(&["/repo/./app/icon.png"]);
    let routes = collect_metadata_routes(Path::new("/repo/app"), &files, |_, _| {
        MetadataExportCheck::Absent
    });
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0].path, "/icon.png");
}
