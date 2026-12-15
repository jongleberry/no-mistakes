//! Static Playwright file matchers shared by runner catalogs and selector discovery.
use ::regex::Regex;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpressionElement, Expression};
use oxc_span::GetSpan;

mod regex;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Patterns {
    pub globs: Vec<String>,
    pub regexes: Vec<Regex>,
    pub warnings: Vec<PatternWarning>,
}

impl Patterns {
    pub fn project_ignore(
        root: Option<Self>,
        project: Option<Self>,
        fallback: bool,
    ) -> Self {
        // A project may override root ignores. Only use the effective value
        // for rejection, preserving the existing resolved catalog projection.
        if fallback {
            return project.or(root).unwrap_or_default();
        }
        let mut values = root.unwrap_or_default();
        values.extend(project.unwrap_or_default());
        values
    }

    pub fn opaque_spread(span: oxc_span::Span, source: &str, path: &Path, key: &str) -> Self {
        let line = source[..span.start as usize]
            .bytes()
            .filter(|b| *b == b'\n')
            .count()
            + 1;
        Self {
            warnings: vec![PatternWarning {
                path: path.to_owned(),
                line,
                property: key.to_owned(),
                expression: span.source_text(source).to_owned(),
            }],
            ..Self::default()
        }
    }

    pub fn parse(
        expression: &Expression<'_>,
        source: &str,
        path: &Path,
        name: &str,
        property_start: u32,
    ) -> Self {
        let offset = property_start as usize;
        let line = source[..offset.min(source.len())]
            .bytes()
            .filter(|byte| *byte == b'\n')
            .count()
            + 1;
        let location = PatternWarning {
            path: path.to_path_buf(),
            line,
            property: name.to_string(),
            expression: expression.span().source_text(source).to_string(),
        };
        let mut result = Self::default();
        let expression = unwrap_ts_wrappers(expression);
        if let Expression::ArrayExpression(array) = expression {
            for element in &array.elements {
                match element {
                    ArrayExpressionElement::SpreadElement(_)
                    | ArrayExpressionElement::Elision(_) => {
                        result.unsupported(&location);
                    }
                    _ => result.literal(element.to_expression(), source, &location),
                }
            }
        } else {
            result.literal(expression, source, &location);
        }
        result
    }

    fn literal(&mut self, expression: &Expression<'_>, source: &str, location: &PatternWarning) {
        match unwrap_ts_wrappers(expression) {
            Expression::StringLiteral(value) => {
                self.glob(crate::ast::js_literal(value).into_owned(), location)
            }
            Expression::TemplateLiteral(value) if value.expressions.is_empty() => {
                self.glob(crate::ast::template_literal_text(value, source), location);
            }
            Expression::RegExpLiteral(value) => {
                match regex::compile(value.regex.pattern.text.as_str(), value.regex.flags) {
                    Some(regex) => self.regexes.push(regex),
                    None => self.unsupported(location),
                }
            }
            _ => self.unsupported(location),
        }
    }

    fn glob(&mut self, value: String, location: &PatternWarning) {
        if globset::Glob::new(&no_mistakes_rule_kernel::paths::normalize_glob(&value)).is_ok() {
            self.globs.push(value);
        } else {
            self.unsupported(location);
        }
    }

    fn unsupported(&mut self, location: &PatternWarning) {
        self.warnings.push(location.clone());
    }

    pub fn extend(&mut self, other: Self) {
        self.globs.extend(other.globs);
        self.regexes.extend(other.regexes);
        self.warnings.extend(other.warnings);
    }

    pub fn regex_matches(&self, path: &Path) -> bool {
        let absolute = super::paths::slash_path(path);
        self.regexes.iter().any(|regex| regex.is_match(&absolute))
    }
}

/// Extra matching information alongside the legacy public string-glob fields.
#[derive(Clone, Debug, Default)]
pub struct PatternOptions {
    pub test_match: Patterns,
    pub test_ignore: Patterns,
}

impl PatternOptions {
    /// With no testDir, any relative glob or unknown alternative may include
    /// the file. A literal ignore regex alone is enough to exclude it.
    pub(crate) fn may_match(&self, path: &Path) -> bool {
        let Some(native) = path.to_str() else {
            return true;
        };
        self.may_match_paths(native, &super::paths::slash_path(path))
    }

    pub(crate) fn may_match_paths(&self, native: &str, portable: &str) -> bool {
        let matches = |patterns: &Patterns| {
            patterns.regexes.iter().any(|regex| {
                regex.is_match(native) || (native != portable && regex.is_match(portable))
            })
        };
        let include = &self.test_match;
        (!include.globs.is_empty() || !include.warnings.is_empty() || matches(include))
            && !matches(&self.test_ignore)
    }
}

#[derive(Clone, Debug)]
pub struct PatternWarning {
    pub path: PathBuf,
    pub line: usize,
    pub property: String,
    pub expression: String,
}

impl PatternWarning {
    pub fn render(&self, root: &Path) -> String {
        let path = no_mistakes_rule_kernel::paths::relative_slash_path(root, &self.path);
        format!("{path}:{}: Playwright {} cannot be fully analyzed statically; test selection and coverage are uncertain for this project. Use string globs or supported RegExp literals (without lookaround, backreferences, Unicode character classes, identity escapes, or v-mode).", self.line, self.property)
    }
}

#[cfg(test)]
mod boundary_tests;
