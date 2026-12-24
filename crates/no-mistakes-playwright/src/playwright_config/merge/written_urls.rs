use crate::ast::js_literal;
use oxc_ast::ast::{Expression, IdentifierReference, StringLiteral, TemplateLiteral};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeMap, BTreeSet};

/// The absolute URLs that an expression spells out, also behind a local name.
/// `process.env.BASE_URL ?? "http://localhost:3000"` names one origin of the app
/// even though its value is unknown.
pub fn written_urls<'a>(
    expression: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Vec<String> {
    let mut found = WrittenUrls::default();
    let mut seen = BTreeSet::new();
    let mut pending = vec![expression];
    while let Some(expression) = pending.pop() {
        found.visit_expression(expression);
        for name in std::mem::take(&mut found.names) {
            let bound = bindings.get(&name);
            if seen.insert(name) {
                pending.extend(bound);
            }
        }
    }
    found.urls.into_iter().collect()
}

#[derive(Default)]
struct WrittenUrls {
    urls: BTreeSet<String>,
    names: Vec<String>,
}

impl WrittenUrls {
    fn add(&mut self, text: &str) {
        if text.starts_with("http://") || text.starts_with("https://") {
            self.urls.insert(text.to_owned());
        }
    }
}

impl<'a> Visit<'a> for WrittenUrls {
    fn visit_string_literal(&mut self, literal: &StringLiteral<'a>) {
        self.add(&js_literal(literal));
    }

    fn visit_template_literal(&mut self, template: &TemplateLiteral<'a>) {
        if let Some(text) = template
            .single_quasi()
            .as_ref()
            .and_then(|text| text.as_str())
        {
            self.add(text);
        }
        walk::walk_template_literal(self, template);
    }

    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        self.names.push(identifier.name.to_string());
    }
}
