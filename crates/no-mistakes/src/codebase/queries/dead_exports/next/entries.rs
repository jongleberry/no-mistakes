use super::{is_default_value, Export};
use nodejs_semver::Range;

/// These entries live beside app or pages, never inside a route segment.
pub(super) fn project_file(stem: &str) -> bool {
    matches!(
        stem,
        "instrumentation" | "instrumentation-client" | "middleware" | "proxy" | "mdx-components"
    )
}

pub(super) fn reason(stem: &str, ext: &str, export: &Export) -> Option<&'static str> {
    let default = is_default_value(export);
    let name = export.name.as_str();
    if stem == "mdx-components" {
        return (!default && name == "useMDXComponents").then_some("next-mdx-components");
    }
    if !matches!(ext, "js" | "ts") {
        return None;
    }
    match stem {
        "instrumentation" if !default && matches!(name, "register" | "onRequestError") => {
            Some("next-instrumentation")
        }
        "instrumentation-client" if !default && name == "onRouterTransitionStart" => {
            Some("next-instrumentation-client")
        }
        "middleware" | "proxy" if default || name == stem || name == "config" => {
            Some(if stem == "proxy" {
                "next-proxy"
            } else {
                "next-middleware"
            })
        }
        _ => None,
    }
}

// A workspace or catalog reference with no readable version cannot rule out
// a consumer. A known range must intersect the feature's lifetime.
pub(super) fn supported(stem: &str, export: &Export, version: &str) -> bool {
    let required = match stem {
        "forbidden" | "unauthorized" => ">=15.1.0",
        "global-not-found" => ">=15.4.0",
        "instrumentation" if export.name == "onRequestError" => ">=15",
        "instrumentation" => ">=13.2.0",
        "instrumentation-client" => ">=15.3.0",
        "middleware" => ">=12",
        "proxy" => ">=16",
        "mdx-components" => ">=13.1.2",
        _ if export.name == "maxDuration" && !is_default_value(export) => ">=13.4.10",
        // A default component's local name is not a named segment option.
        "page" | "layout" if is_default_value(export) => ">=13",
        "page" | "layout" => match export.name.as_str() {
            "metadata" | "generateMetadata" => ">=13.2.0",
            "viewport" | "generateViewport" => ">=14",
            "experimental_ppr" => "15",
            "instant" | "prefetch" => ">=16.3.0",
            "ensureStatic" => ">=16.4.0",
            _ => ">=13",
        },
        "route" => ">=13.2.0",
        "next.config" => return true,
        "template" | "loading" | "error" | "not-found" => ">=13",
        "global-error" => ">=13.1.0",
        "sitemap" if export.name == "generateSitemaps" && !is_default_value(export) => ">=13.3.2",
        // Parallel route defaults and file-based metadata arrived together.
        _ => ">=13.3.0",
    };
    Range::parse(version).map_or(true, |range| {
        range.allows_any(&Range::parse(required).expect("valid Next.js version range"))
    })
}
