use regex::Regex;
use std::sync::LazyLock;

const IDENTIFIER: &str = r"[_\p{XID_Start}][_\p{XID_Continue}]*";

static MODULE_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"\A{IDENTIFIER}\z")).expect("Swift module identifier"));

static IMPORT_EVENTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        concat!(
            r"(?P<directive>#(?:if|elseif|else|endif))(?:[\x00\x0B\t\r\n (!;}})\].]|$)|",
            r"\bimport[\x00\x0B\t\r\n ]+",
            r"(?:(?:typealias|struct|class|enum|protocol|let|var|func)[\x00\x0B\t\r\n ]+)?",
            r"(?P<module>{0}|\x60{0}\x60)(?:[\x00\x0B\t\r\n .;]|$)"
        ),
        IDENTIFIER,
    ))
    .expect("Swift directives and imports")
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SwiftImportEvent<'a> {
    Directive {
        directive: &'a str,
        tail: &'a str,
        line: usize,
    },
    Import {
        module: &'a str,
        line: usize,
    },
}

pub(crate) fn valid_swift_module_name(name: &str) -> bool {
    MODULE_NAME.is_match(name)
}

/// Scans `masked_source` (produced by `swift_declaration_mask`) in one pass,
/// emitting conditional-compilation directives and imported module names with
/// 1-based line numbers.
pub(crate) fn visit_swift_import_events(
    masked_source: &str,
) -> impl Iterator<Item = SwiftImportEvent<'_>> + '_ {
    let mut previous_offset = 0;
    let mut line = 1;
    IMPORT_EVENTS
        .captures_iter(masked_source)
        .map(move |event| {
            let matched = event.get(0).expect("event match");
            line += memchr::memchr_iter(
                b'\n',
                &masked_source.as_bytes()[previous_offset..matched.start()],
            )
            .count();
            previous_offset = matched.start();
            if let Some(directive) = event.name("directive") {
                return SwiftImportEvent::Directive {
                    directive: directive.as_str(),
                    tail: &masked_source[directive.end()..],
                    line,
                };
            }
            let module = event
                .name("module")
                .expect("import module")
                .as_str()
                .trim_matches('`');
            SwiftImportEvent::Import { module, line }
        })
}

/// Extracts sorted, deduplicated module names from `masked_source`
/// (produced by `swift_declaration_mask`).
pub(crate) fn extract_swift_imports(masked_source: &str) -> Vec<String> {
    let mut imports: Vec<String> = visit_swift_import_events(masked_source)
        .filter_map(|event| match event {
            SwiftImportEvent::Import { module, .. } => Some(module.to_string()),
            SwiftImportEvent::Directive { .. } => None,
        })
        .collect();
    imports.sort();
    imports.dedup();
    imports
}
