use super::super::policy::evaluate_image;
use super::{finding, AnalysisDiagnostics, CompiledOptions, Unanalyzable};
use std::borrow::Cow;

pub(super) fn check_directives(
    rel: &str,
    source: &str,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
) -> bool {
    if let Some((line, image)) = detect_frontend(source) {
        evaluate_image(
            rel,
            line,
            "`syntax` frontend",
            &image,
            opts,
            policy,
            diagnostics,
        );
        diagnostics.unanalyzable(
            policy,
            finding(
                rel,
                line,
                "unanalyzable",
                "Dockerfile selects an external frontend; its interpretation cannot be verified by the bundled parser.".to_owned(),
            ),
        );
    }
    let Some((line, escape)) = directive(source, "#", "escape") else {
        return true;
    };
    if escape == "\\" {
        return true;
    }
    diagnostics.unanalyzable(
        policy,
        finding(
            rel,
            line,
            "unanalyzable",
            "Dockerfile uses an unsupported escape directive; use the default backslash escape to verify image references.".to_owned(),
        ),
    );
    false
}

fn detect_frontend(source: &str) -> Option<(usize, Cow<'_, str>)> {
    let (header, skipped) = if source.starts_with("#!") {
        (source.split_once('\n')?.1, 1)
    } else {
        (source, 0)
    };
    if let Some((line, value)) =
        directive(header, "#", "syntax").or_else(|| directive(header, "//", "syntax"))
    {
        let image = value.split_once(' ').map_or(value, |(image, _)| image);
        return Some((line + skipped, Cow::Borrowed(image)));
    }
    if !header.trim_start().starts_with('{') {
        return None;
    }
    let object: serde_json::Value = serde_json::from_str(header).ok()?;
    let image = object.get("syntax")?.as_str()?;
    let first_line = header
        .lines()
        .take_while(|line| line.trim().is_empty())
        .count()
        + 1;
    Some((skipped + first_line, Cow::Owned(image.to_owned())))
}

fn directive<'a>(source: &'a str, prefix: &str, wanted: &str) -> Option<(usize, &'a str)> {
    let mut seen = 0_u8;
    for (index, line) in source.lines().enumerate() {
        let header = if wanted == "escape" {
            line.trim_start()
        } else {
            line
        };
        let (key, value) = header.strip_prefix(prefix)?.trim_start().split_once('=')?;
        let (key, value) = (key.trim_end(), value.trim());
        let bit = if key.eq_ignore_ascii_case("syntax") {
            1
        } else if key.eq_ignore_ascii_case("escape") {
            2
        } else if key.eq_ignore_ascii_case("check") {
            4
        } else {
            break;
        };
        if value.is_empty() || seen & bit != 0 {
            break;
        }
        if key.eq_ignore_ascii_case(wanted) {
            return Some((index + 1, value));
        }
        seen |= bit;
    }
    None
}
