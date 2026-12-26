use super::routes::{
    build_route_set, destination_matches, is_page_file, matches_route_segments,
    route_from_page_relative, should_skip_destination, strip_query_and_hash,
};
use super::scan::{contains_word, word_line};
use super::RULE_ID;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod extract;
mod named_section;

#[test]
fn route_helpers_build_and_match_app_router_paths() {
    assert_eq!(RULE_ID, "nextjs-redirect-destinations");
    assert!(is_page_file(Path::new("app/about/page.tsx")));
    assert!(is_page_file(Path::new("app/about/page.ts")));
    assert!(is_page_file(Path::new("app/about/page.jsx")));
    assert!(is_page_file(Path::new("app/about/page.js")));
    assert!(!is_page_file(Path::new("app/about/layout.tsx")));
    assert!(!is_page_file(Path::new("app/about/page.mdx")));

    assert_eq!(
        route_from_page_relative(Path::new("page.tsx")).as_deref(),
        Some("/")
    );
    assert_eq!(
        route_from_page_relative(Path::new("(auth)/login/page.tsx")).as_deref(),
        Some("/login")
    );
    assert_eq!(
        route_from_page_relative(Path::new("@modal/settings/page.tsx")).as_deref(),
        Some("/settings")
    );
    assert_eq!(
        route_from_page_relative(Path::new("feed/@modal/(..)photo/[id]/page.tsx")),
        None
    );
    assert_eq!(
        route_from_page_relative(Path::new("_secret/page.tsx")),
        None
    );
    assert_eq!(
        route_from_page_relative(Path::new("blog/_draft/page.tsx")),
        None
    );
    assert_eq!(
        route_from_page_relative(Path::new("about/layout.tsx")),
        None
    );
    assert_eq!(
        route_from_page_relative(Path::new("a/../b/page.tsx")).as_deref(),
        Some("/a/b")
    );

    let routes = build_route_set(
        &[
            PathBuf::from("/repo/app/page.tsx"),
            PathBuf::from("/repo/app/about/page.tsx"),
            PathBuf::from("/repo/app/_secret/page.tsx"),
            PathBuf::from("/repo/app/blog/[slug]/page.tsx"),
            PathBuf::from("/repo/src/app/ignored/page.tsx"),
            PathBuf::from("/repo/app/about/layout.tsx"),
        ],
        Path::new("/repo/app"),
    );
    assert_eq!(
        routes,
        BTreeSet::from([
            "/".to_string(),
            "/about".to_string(),
            "/blog/[slug]".to_string()
        ])
    );

    assert_eq!(strip_query_and_hash("/about?x=1#top"), "/about");
    assert_eq!(strip_query_and_hash("/about#top"), "/about");
    assert!(should_skip_destination("https://example.com"));
    assert!(should_skip_destination("//cdn.example.com"));
    assert!(should_skip_destination("/:slug"));
    assert!(!should_skip_destination("/about"));

    assert!(destination_matches(&routes, "/about"));
    assert!(destination_matches(&routes, "/blog/hello"));
    assert!(!destination_matches(&routes, "/gone"));
    assert!(destination_matches(&routes, "/"));
    assert!(!destination_matches(&routes, "/missing"));

    assert!(matches_route_segments(
        &["blog", "[slug]"],
        &["blog", "hello"]
    ));
    assert!(!matches_route_segments(
        &["blog", "[slug]"],
        &["blog", "hello", "extra"]
    ));
    assert!(matches_route_segments(
        &["docs", "[...slug]"],
        &["docs", "a", "b"]
    ));
    assert!(!matches_route_segments(&["docs", "[...slug]"], &["docs"]));
    assert!(matches_route_segments(
        &["optional", "[[...slug]]"],
        &["optional"]
    ));
    assert!(matches_route_segments(&["[...all]"], &["a"]));
}

#[test]
fn word_helpers_require_standalone_tokens() {
    assert!(contains_word("async redirects() {}", "redirects"));
    assert!(!contains_word("preredirects() {}", "redirects"));
    assert!(!contains_word("redirectsExtra() {}", "redirects"));
    assert_eq!(
        word_line("const x = 1;\nasync redirects() {}", "redirects"),
        2
    );
    assert_eq!(word_line("nope", "redirects"), 1);
}
