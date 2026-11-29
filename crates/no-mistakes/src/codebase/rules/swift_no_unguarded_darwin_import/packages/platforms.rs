use super::manifest;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Platforms {
    Portable,
    Uncertain,
}

pub(super) fn parse_platforms(body: &str) -> Platforms {
    let Some(expr) = manifest::top_level_label_value(body, "platforms") else {
        return Platforms::Portable;
    };
    let Some(items_body) = manifest::array_body(expr) else {
        return Platforms::Uncertain;
    };
    let items = manifest::split_top_level_items(items_body);
    if items.is_empty() {
        return Platforms::Portable;
    }
    for item in items {
        if !is_known_platform(item) {
            return Platforms::Uncertain;
        }
    }
    Platforms::Portable
}

fn is_known_platform(item: &str) -> bool {
    let Some((name, args)) = manifest::call_name_and_args(item) else {
        return false;
    };
    match name {
        "macOS" | "iOS" | "tvOS" | "watchOS" | "visionOS" | "macCatalyst" | "driverKit"
        | "linux" | "windows" | "android" | "openbsd" | "freebsd" | "wasi" => true,
        "custom" => manifest::split_top_level_items(args)
            .into_iter()
            .next()
            .and_then(manifest::static_string_literal)
            .is_some_and(|platform| {
                matches!(
                    platform.to_ascii_lowercase().as_str(),
                    "macos"
                        | "ios"
                        | "tvos"
                        | "watchos"
                        | "visionos"
                        | "maccatalyst"
                        | "driverkit"
                        | "osx"
                        | "xros"
                        | "linux"
                        | "windows"
                        | "android"
                        | "openbsd"
                        | "freebsd"
                        | "wasi"
                        | "cygwin"
                        | "haiku"
                )
            }),
        _ => false,
    }
}
