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
        "page" | "layout" if !is_default_value(export) => match export.name.as_str() {
            "experimental_ppr" => "15",
            "ensureStatic" | "instant" | "prefetch" => ">=16",
            _ => return true,
        },
        _ => return true,
    };
    Range::parse(version).map_or(true, |range| {
        range.allows_any(&Range::parse(required).expect("valid Next.js version range"))
    })
}
