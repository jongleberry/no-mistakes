use crate::ast::{js_literal, property_key_name};
use crate::url::split_origin;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Expression, IdentifierReference, LogicalOperator, ObjectPropertyKind, StringLiteral,
    TemplateLiteral,
};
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
    found.visit_expression(expression);
    found.with_names(bindings)
}

/// The absolute URLs in the parts of a `use` value that can supply `key`. A URL
/// in another setting, such as a `Referer` header, is not an origin of the app.
pub fn supplied_urls<'a>(
    used: &'a Expression<'a>,
    key: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Vec<String> {
    let mut found = WrittenUrls::default();
    let mut aliases = BTreeSet::new();
    let mut pending = vec![used];
    while let Some(expression) = pending.pop() {
        match unwrap_ts_wrappers(expression) {
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    let name = match property {
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            pending.push(&spread.argument);
                            continue;
                        }
                        ObjectPropertyKind::ObjectProperty(p) => property_key_name(&p.key),
                        ObjectPropertyKind::MethodProperty(p) => property_key_name(&p.key),
                    };
                    if name.is_none_or(|name| name == key) {
                        found.visit_object_property_kind(property);
                    }
                }
            }
            Expression::ConditionalExpression(choice) => {
                pending.extend([&choice.consequent, &choice.alternate]);
            }
            Expression::LogicalExpression(logical) => {
                if logical.operator != LogicalOperator::And {
                    pending.push(&logical.left);
                }
                pending.push(&logical.right);
            }
            Expression::Identifier(id) => {
                if aliases.insert(id.name.as_str()) {
                    pending.extend(bindings.get(id.name.as_str()));
                }
            }
            other => found.visit_expression(other),
        }
    }
    found.with_names(bindings)
}

#[derive(Default)]
struct WrittenUrls {
    urls: BTreeSet<String>,
    names: Vec<String>,
}

impl WrittenUrls {
    /// Adds the URLs behind every local name that was seen.
    fn with_names<'a>(mut self, bindings: &BTreeMap<String, &'a Expression<'a>>) -> Vec<String> {
        let mut seen = BTreeSet::new();
        while let Some(name) = self.names.pop() {
            let bound = bindings.get(&name);
            if seen.insert(name) {
                bound
                    .into_iter()
                    .for_each(|bound| self.visit_expression(bound));
            }
        }
        self.urls.into_iter().collect()
    }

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
        } else if let Some(text) = template
            .quasis
            .first()
            .map(|first| first.value.raw.as_str())
        {
            // `https://shop.example.com/${locale}` spells its origin out. Without
            // a character after the host, the host can go on in the expression.
            if let Some((origin, _)) = split_origin(text).filter(|(it, _)| it.len() < text.len()) {
                self.add(origin);
            }
        }
        walk::walk_template_literal(self, template);
    }

    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        self.names.push(identifier.name.to_string());
    }
}

/// The absolute URLs in the parts of a project expression that can supply
/// `key` through a whole `use` value: object properties named `use`, reached
/// through transparent positions (spreads, conditional and logical branches,
/// local aliases). A spread that supplies the whole `use` keeps the origin of
/// the app visible, so a spec with that absolute URL does not lose its match
/// without a warning.
pub fn project_use_urls<'a>(
    expression: &'a Expression<'a>,
    key: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Vec<String> {
    let mut uses: Vec<&'a Expression<'a>> = Vec::new();
    let mut aliases = BTreeSet::new();
    let mut pending = vec![expression];
    while let Some(expression) = pending.pop() {
        match unwrap_ts_wrappers(expression) {
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    match property {
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            pending.push(&spread.argument);
                        }
                        ObjectPropertyKind::ObjectProperty(p) => {
                            if property_key_name(&p.key).is_none_or(|name| name == "use") {
                                uses.push(&p.value);
                            }
                        }
                        ObjectPropertyKind::MethodProperty(_) => {}
                    }
                }
            }
            Expression::ConditionalExpression(choice) => {
                pending.extend([&choice.consequent, &choice.alternate]);
            }
            Expression::LogicalExpression(logical) => {
                if logical.operator != LogicalOperator::And {
                    pending.push(&logical.left);
                }
                pending.push(&logical.right);
            }
            Expression::Identifier(id) => {
                if aliases.insert(id.name.as_str()) {
                    pending.extend(bindings.get(id.name.as_str()));
                }
            }
            _ => {}
        }
    }
    let mut urls: Vec<String> = uses
        .into_iter()
        .flat_map(|used| supplied_urls(used, key, bindings))
        .collect();
    urls.sort();
    urls.dedup();
    urls
}
