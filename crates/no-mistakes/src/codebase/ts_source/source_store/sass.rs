use super::{once_lock_slot, SourceStore};
use dashmap::DashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(super) type Slots = DashMap<PathBuf, Arc<OnceLock<Arc<Loads>>>>;

impl SourceStore {
    pub(crate) fn has_sass_loads(&self) -> bool {
        self.sass.get().is_some()
    }

    pub(crate) fn sass_loads(&self, path: &Path) -> Arc<Loads> {
        let slot = once_lock_slot(self.sass.get_or_init(DashMap::new), path.to_owned());
        slot.get_or_init(|| {
            self.increment("sass.parses", 1);
            Arc::new(match self.read_source_path(path) {
                Ok(source) => parse(&source, path.extension().is_some_and(|ext| ext == "sass")),
                Err(error) => Loads {
                    paths: Vec::new(),
                    gaps: vec![format!("Unreadable Sass source: {error}")],
                },
            })
        })
        .clone()
    }
}

use raffia::ast::{AtRulePrelude, ImportPreludeHref, InterpolableStr, Statement, Stylesheet};
use raffia::{Parser, Syntax};

#[derive(Default, Debug)]
pub(crate) struct Loads {
    pub paths: Vec<(String, bool)>,
    pub gaps: Vec<String>,
}

impl Loads {
    fn literal(&mut self, path: &str, import: bool) {
        if path.starts_with("sass:")
            || (import
                && (path.ends_with(".css")
                    || ["http://", "https://", "//"]
                        .iter()
                        .any(|prefix| path.starts_with(prefix))))
        {
            return;
        }
        self.paths.push((path.to_owned(), import));
    }

    fn path(&mut self, path: &InterpolableStr<'_>, import: bool) {
        if let InterpolableStr::Literal(value) = path {
            self.literal(&value.value, import);
        } else {
            self.gaps.push("Interpolated Sass load".into());
        }
    }

    fn statements(&mut self, statements: &[Statement<'_>]) {
        for statement in statements {
            match statement {
                Statement::AtRule(rule) => {
                    match &rule.prelude {
                        Some(AtRulePrelude::SassUse(value)) => self.path(&value.path, false),
                        Some(AtRulePrelude::SassForward(value)) => self.path(&value.path, false),
                        Some(AtRulePrelude::SassImport(value)) => {
                            for path in &value.paths {
                                self.literal(&path.value, true);
                            }
                        }
                        Some(AtRulePrelude::Import(value))
                            if value.media.is_none()
                                && value.layer.is_none()
                                && value.supports.is_none() =>
                        {
                            if let ImportPreludeHref::Str(path) = &value.href {
                                self.path(path, true);
                            }
                        }
                        _ => {}
                    }
                    if let Some(block) = &rule.block {
                        self.statements(&block.statements);
                    }
                }
                Statement::QualifiedRule(rule) => self.statements(&rule.block.statements),
                _ => {}
            }
        }
    }
}

fn parse(source: &str, indented: bool) -> Loads {
    let mut parser = Parser::new(source, if indented { Syntax::Sass } else { Syntax::Scss });
    let mut loads = Loads::default();
    match parser.parse::<Stylesheet>() {
        Ok(sheet) => loads.statements(&sheet.statements),
        Err(error) => loads
            .gaps
            .push(format!("Sass syntax error: {}", error.kind)),
    }
    for error in parser.recoverable_errors() {
        loads
            .gaps
            .push(format!("Sass syntax error: {}", error.kind));
    }
    loads
}
