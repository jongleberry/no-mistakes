#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) enum MetadataKind {
    Robots,
    Manifest,
    Sitemap,
    Image,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct MetadataFile<'a> {
    pub(crate) kind: MetadataKind,
    pub(crate) stem: &'a str,
    pub(crate) extension: &'a str,
    pub(crate) dynamic: bool,
}

impl MetadataFile<'_> {
    pub(crate) fn root_only(&self) -> bool {
        matches!(self.kind, MetadataKind::Robots | MetadataKind::Manifest)
            || (self.stem == "favicon" && self.extension == "ico")
    }
}

pub(crate) fn classify(filename: &str) -> Option<MetadataFile<'_>> {
    let (stem, extension) = filename.rsplit_once('.')?;
    let dynamic = matches!(extension, "js" | "jsx" | "ts" | "tsx");
    if stem == "favicon" && extension == "ico" {
        return Some(MetadataFile {
            kind: MetadataKind::Image,
            stem,
            extension,
            dynamic: false,
        });
    }
    if stem == "robots" && (dynamic || extension == "txt") {
        return Some(MetadataFile {
            kind: MetadataKind::Robots,
            stem,
            extension,
            dynamic,
        });
    }
    if stem == "manifest" && (dynamic || matches!(extension, "json" | "webmanifest")) {
        return Some(MetadataFile {
            kind: MetadataKind::Manifest,
            stem,
            extension,
            dynamic,
        });
    }
    if stem == "sitemap" && (dynamic || extension == "xml") {
        return Some(MetadataFile {
            kind: MetadataKind::Sitemap,
            stem,
            extension,
            dynamic,
        });
    }
    image_metadata(stem, extension, dynamic)
}

fn image_metadata<'a>(
    stem: &'a str,
    extension: &'a str,
    dynamic: bool,
) -> Option<MetadataFile<'a>> {
    let numbered = |base: &str| {
        stem == base
            || stem
                .strip_prefix(base)
                .is_some_and(|suffix| suffix.len() == 1 && suffix.as_bytes()[0].is_ascii_digit())
    };
    let valid = if dynamic {
        numbered("icon")
            || numbered("apple-icon")
            || numbered("opengraph-image")
            || numbered("twitter-image")
    } else if numbered("icon") {
        matches!(extension, "ico" | "jpg" | "jpeg" | "png" | "svg")
    } else if numbered("apple-icon") {
        matches!(extension, "jpg" | "jpeg" | "png")
    } else if numbered("opengraph-image") || numbered("twitter-image") {
        matches!(extension, "jpg" | "jpeg" | "png" | "gif")
    } else {
        stem == "opengraph-video" && matches!(extension, "mp4" | "webm")
    };
    valid.then_some(MetadataFile {
        kind: MetadataKind::Image,
        stem,
        extension,
        dynamic,
    })
}

pub(crate) fn static_parent_pattern(pattern: &str) -> String {
    pattern
        .split('/')
        .map(static_segment)
        .collect::<Vec<_>>()
        .join("/")
}

fn static_segment(segment: &str) -> String {
    if segment.starts_with(':') || matches!(segment, "*" | "**") {
        return "-".to_string();
    }
    let mut normalized = segment.to_string();
    while let Some(captures) = parameter_pattern().captures(&normalized) {
        normalized = format!("{}-{}", &captures[1], &captures[3]);
    }
    normalized
}

fn parameter_pattern() -> &'static regex::Regex {
    static PATTERN: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    PATTERN.get_or_init(|| regex::Regex::new(r"^([^\[]*)\[((?:\[[^\]]*\])|[^\]]+)\](.*)$").unwrap())
}
