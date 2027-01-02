use super::super::diagnostics::{QueryDiagnostics, Reason};
use super::super::shared::Target;
use super::next;
use crate::codebase::ts_source::facts::TsFactMap;
use crate::codebase::ts_symbols::{Export, FileSymbols};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod ast;
mod collector;
mod main_config;
mod preview;
mod story_meta;
pub(crate) use collector::StorybookCollector;
use story_meta::{NamedVerdict, StoryMeta};

enum Role<'a> {
    Main {
        cjs_exports: BTreeSet<String>,
    },
    Preview {
        uncertain: bool,
    },
    Story {
        uncertain: bool,
        meta: std::borrow::Cow<'a, StoryMeta>,
    },
}

pub(super) struct StorybookContext<'a> {
    role: Role<'a>,
    gaps: Vec<(PathBuf, Reason, String)>,
}

impl<'a> StorybookContext<'a> {
    pub(super) fn analyze(
        target: &Target,
        collector: Option<&'a StorybookCollector>,
        facts: &TsFactMap,
        symbols: &FileSymbols,
        source: &Arc<str>,
    ) -> Option<Self> {
        let collector = collector?;
        let configs = collector.configs();
        if configs.contains(&target.abs_file) {
            let cjs_exports = if symbols.commonjs_exports == 0
                || symbols.listed_exports().any(next::is_default_value)
            {
                BTreeSet::new()
            } else {
                let start = symbols
                    .exports
                    .len()
                    .saturating_sub(symbols.commonjs_exports);
                symbols.exports[start..]
                    .iter()
                    .filter(|export| !export.is_type_only)
                    .map(|export| export.name.clone())
                    .collect()
            };
            return Some(Self {
                role: Role::Main { cjs_exports },
                gaps: Vec::new(),
            });
        }
        if let Some(preview) = preview::classify(target, configs) {
            return Some(preview);
        }
        classify_story(target, collector, facts, symbols, source)
    }

    pub(super) fn apply_gaps(&self, diagnostics: &mut QueryDiagnostics, root: &Path) {
        for (file, reason, message) in &self.gaps {
            diagnostics.record_gap_once(file, root, *reason, message.clone());
        }
    }

    pub(super) fn evaluate(&self, export: &Export) -> (Option<&'static str>, bool) {
        if export.is_type_only {
            return (None, false);
        }
        match &self.role {
            Role::Main { cjs_exports } => (
                (next::is_default_value(export) || cjs_exports.contains(&export.name))
                    .then_some("storybook-config"),
                false,
            ),
            Role::Preview { uncertain } => {
                let consumed = preview::is_preview_export(export);
                (
                    consumed.then_some("storybook-preview"),
                    consumed && *uncertain,
                )
            }
            Role::Story { uncertain, meta } => {
                if next::is_default_value(export) || export.name == "__namedExportsOrder" {
                    return (Some("storybook-story"), *uncertain);
                }
                match meta.evaluate_named(&export.name) {
                    NamedVerdict::Included => (Some("storybook-story"), *uncertain),
                    NamedVerdict::Excluded => (None, false),
                    NamedVerdict::Uncertain => (Some("storybook-story"), true),
                }
            }
        }
    }
}

fn classify_story<'a>(
    target: &Target,
    collector: &'a StorybookCollector,
    facts: &TsFactMap,
    symbols: &FileSymbols,
    source: &Arc<str>,
) -> Option<StorybookContext<'a>> {
    if is_declaration_file(&target.abs_file)
        || !symbols.listed_exports().any(next::is_default_value)
    {
        return None;
    }
    let rel_target = target.abs_file.strip_prefix(&target.root).ok()?;
    let mut matched_static = false;
    let mut gaps = Vec::new();
    for cfg in collector.configs() {
        let (globs, incomplete) = match collector.config_stories(target, facts, cfg) {
            Ok(result) => result,
            Err(gap) => {
                gaps.push(gap);
                continue;
            }
        };
        if !globs.is_empty()
            && build_story_globset(&globs).is_ok_and(|matcher| matcher.is_match(rel_target))
        {
            matched_static = true;
            break;
        }
        if incomplete {
            gaps.push((
                cfg.clone(),
                Reason::UnresolvedGlob,
                "configured Storybook config stories field cannot be statically evaluated".into(),
            ));
        }
    }
    if !matched_static && gaps.is_empty() {
        return None;
    }
    let meta = match collector.story_meta() {
        Some(meta) => std::borrow::Cow::Borrowed(meta),
        None => std::borrow::Cow::Owned(
            target
                .session
                .with_program(&target.abs_file, source, story_meta::parse)
                .unwrap_or_else(|_| StoryMeta::opaque()),
        ),
    };
    Some(StorybookContext {
        role: Role::Story {
            uncertain: !matched_static,
            meta,
        },
        gaps: if matched_static { Vec::new() } else { gaps },
    })
}

pub(super) fn build_story_globset(patterns: &[String]) -> Result<GlobSet, globset::Error> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let normalized = crate::codebase::glob_normalize::normalize(pattern);
        builder.add(
            GlobBuilder::new(&normalized)
                .backslash_escape(true)
                .literal_separator(true)
                .build()?,
        );
    }
    builder.build()
}

fn is_declaration_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.ends_with(".d.ts") || name.ends_with(".d.mts") || name.ends_with(".d.cts")
        })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
