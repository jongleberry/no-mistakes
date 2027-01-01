use crate::postgres::EmbeddedSqlOptions;
use no_mistakes_core::fx::FxHashMap;
use no_mistakes_ts_facts::ast::{js_literal, template_quasi_text};
use oxc_ast::ast::{Program, StringLiteral, TemplateElement};
use oxc_ast_visit::Visit;

/// Check each candidate spelling once per program, including literal names
/// decoded by the parser. Identical selections need no source search.
#[derive(Default)]
pub(super) struct ProfileNames<'p> {
    present: FxHashMap<&'p str, bool>,
}

impl<'p> ProfileNames<'p> {
    pub(super) fn new(
        profiles: &'p [EmbeddedSqlOptions],
        source: &str,
        program: &Program<'_>,
    ) -> Self {
        let mut names = Self::default();
        // Unicode escapes can also spell identifiers. Keep the original
        // profiles in that case, including for a recovered program.
        if source.contains("\\u") {
            return names;
        }
        let escaped = source.contains('\\');
        let mut check = |name: &'p String| {
            names.present.entry(name).or_insert_with(|| {
                (escaped && !plain_name(name)) || contains_exact_token(source, name)
            });
        };
        let first = &profiles[0];
        if profiles
            .iter()
            .any(|p| p.executor_names != first.executor_names)
        {
            profiles
                .iter()
                .flat_map(|p| &p.executor_names)
                .for_each(&mut check);
        }
        if profiles
            .iter()
            .any(|p| p.executor_factory_names != first.executor_factory_names)
        {
            profiles
                .iter()
                .flat_map(|p| &p.executor_factory_names)
                .for_each(check);
        }
        if escaped && names.present.values().any(|found| !found) {
            names.visit_program(program);
        }
        names
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.present.get(name).copied().unwrap_or(true)
    }

    fn record(&mut self, name: &str) {
        if let Some(found) = self.present.get_mut(name) {
            *found = true;
        }
    }
}

impl<'a> Visit<'a> for ProfileNames<'_> {
    fn visit_string_literal(&mut self, literal: &StringLiteral<'a>) {
        self.record(&js_literal(literal));
    }

    fn visit_template_element(&mut self, quasi: &TemplateElement<'a>) {
        self.record(&template_quasi_text(quasi));
    }
}

fn plain_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '_' | '$'))
        && name.bytes().all(is_ascii_ident_byte)
        && !matches!(name, "inf" | "Infinity")
}

fn contains_exact_token(source: &str, needle: &str) -> bool {
    let Some(first) = needle.chars().next() else {
        return false;
    };
    let step = first.len_utf8();
    let bytes = source.as_bytes();
    let mut offset = 0;
    while let Some(rel) = source[offset..].find(needle) {
        let start = offset + rel;
        let end = start + needle.len();
        let left_ok = start == 0 || !is_ascii_ident_byte(bytes[start - 1]);
        let right_ok = end == bytes.len() || !is_ascii_ident_byte(bytes[end]);
        if left_ok && right_ok {
            return true;
        }
        offset = start + step;
    }
    false
}

fn is_ascii_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}
