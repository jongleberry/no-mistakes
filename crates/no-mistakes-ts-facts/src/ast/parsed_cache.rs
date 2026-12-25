use crate::fx::FxHashMap;
use cell::CachedProgram;
use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_span::SourceType;
use std::{cell::RefCell, path::Path, rc::Rc, sync::Arc};

struct ProgramOwner {
    allocator: Allocator,
    source: Arc<str>,
    source_type: SourceType,
}

struct ParsedProgram<'a> {
    program: Program<'a>,
    tokens: Option<oxc_allocator::Vec<'a, super::Token>>,
    /// The first diagnostic. `panicked` says whether the parser stopped at it.
    syntax_error: Option<String>,
    panicked: bool,
    diagnostic_offset: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum ParseMode {
    Standard,
    WithTopLevelReturn,
    TypeScriptFallback,
    LegacySymbols,
}

type CachedPrograms = FxHashMap<(Arc<Path>, ParseMode), Result<Rc<CachedProgram>, String>>;

#[expect(clippy::mem_forget, reason = "self_cell disarms its drop guard")]
mod cell {
    use super::{ParsedProgram, ProgramOwner};

    self_cell::self_cell! {
        pub(super) struct CachedProgram {
            owner: ProgramOwner,
            #[covariant]
            dependent: ParsedProgram,
        }
    }
}

/// A same-thread, request-scoped parser cache. OXC programs never cross a
/// thread boundary; only owned facts derived from them may leave the scope.
#[derive(Clone, Default)]
pub struct ParsedProgramCache {
    interned_paths: Rc<RefCell<FxHashMap<Arc<Path>, ()>>>,
    entries: Rc<RefCell<CachedPrograms>>,
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
pub(super) mod tests;

mod fallback;
mod intern;
pub(crate) mod offset;
mod parse;
mod tokens;
pub use parse::legacy_symbols_share_standard_parse;
use parse::parse_program;

impl ParsedProgramCache {
    pub fn with_program<T>(
        &self,
        path: &Path,
        source: Arc<str>,
        analyze: impl for<'a> FnOnce(&'a Program<'a>, &'a str) -> T,
    ) -> Result<T, String> {
        self.with_program_observed(path, source, || {}, analyze)
    }

    pub fn with_program_observed<T>(
        &self,
        path: &Path,
        source: Arc<str>,
        on_parse: impl FnOnce(),
        analyze: impl for<'a> FnOnce(&'a Program<'a>, &'a str) -> T,
    ) -> Result<T, String> {
        let cached = self.cached_program(path, source, ParseMode::Standard, on_parse)?;
        cached.with_dependent(|owner, parsed| match &parsed.syntax_error {
            Some(error) => Err(error.clone()),
            None => Ok(analyze(&parsed.program, owner.source.as_ref())),
        })
    }

    pub fn clear(&self) {
        self.entries.borrow_mut().clear();
        self.interned_paths.borrow_mut().clear();
    }

    pub fn remove_path(&self, path: &Path) {
        let path = crate::path_norm::normalize_path(path);
        self.entries
            .borrow_mut()
            .retain(|(cached, _), _| cached.as_ref() != path.as_path());
    }

    pub fn entry_count(&self) -> usize {
        self.entries.borrow().len()
    }

    /// Whether the preparing thread already parsed this native source mode,
    /// including a recovered program or cached parser failure.
    pub fn contains_path(&self, path: &Path) -> bool {
        let path = crate::path_norm::normalize_path(path);
        self.interned_lookup(&path).is_some_and(|path| {
            let entries = self.entries.borrow();
            [ParseMode::Standard, ParseMode::WithTopLevelReturn]
                .into_iter()
                .any(|mode| entries.contains_key(&(Arc::clone(&path), mode)))
        })
    }

    pub fn parse_error(&self, path: &Path) -> Option<String> {
        let path = crate::path_norm::normalize_path(path);
        let interned = self.interned_lookup(&path)?;
        let entries = self.entries.borrow();
        let cached = [ParseMode::WithTopLevelReturn, ParseMode::Standard]
            .into_iter()
            .find_map(|mode| entries.get(&(Arc::clone(&interned), mode)))?
            .clone();
        match cached {
            Ok(cached) => cached.with_dependent(|_, parsed| parsed.syntax_error.clone()),
            Err(error) => Some(error),
        }
    }

    /// Exposes OXC's recovered program, diagnostic, and fatal-panic status.
    pub fn with_recovered_program_status_observed<T>(
        &self,
        path: &Path,
        source: Arc<str>,
        on_parse: impl FnOnce(),
        analyze: impl for<'a> FnOnce(&'a Program<'a>, &'a str, Option<String>, bool) -> T,
    ) -> Result<T, String> {
        let cached = self.cached_program(path, source, ParseMode::Standard, on_parse)?;
        Ok(cached.with_dependent(|owner, parsed| {
            let _offset = offset::scope(parsed.diagnostic_offset);
            analyze(
                &parsed.program,
                owner.source.as_ref(),
                parsed.syntax_error.clone(),
                parsed.panicked,
            )
        }))
    }

    pub fn with_legacy_symbols_program_observed<T>(
        &self,
        path: &Path,
        source: Arc<str>,
        on_parse: impl FnOnce(),
        analyze: impl for<'a> FnOnce(&'a Program<'a>, &'a str, Option<String>) -> T,
    ) -> Result<T, String> {
        let mode = if legacy_symbols_share_standard_parse(path) {
            ParseMode::Standard
        } else {
            ParseMode::LegacySymbols
        };
        let cached = self.cached_program(path, source, mode, on_parse)?;
        cached.with_dependent(|owner, parsed| match &parsed.syntax_error {
            Some(error) if parsed.panicked => Err(error.clone()),
            _ => Ok(analyze(
                &parsed.program,
                owner.source.as_ref(),
                parsed.syntax_error.clone(),
            )),
        })
    }

    fn cached_program(
        &self,
        path: &Path,
        source: Arc<str>,
        mode: ParseMode,
        on_parse: impl FnOnce(),
    ) -> Result<Rc<CachedProgram>, String> {
        let path = self.intern_path(crate::path_norm::normalize_path(path));
        let mode = mode.for_path(&path);
        let key = (Arc::clone(&path), mode);
        let previous = self.entries.borrow().get(&key).cloned();
        let source = match previous {
            Some(Ok(cached))
                if super::token_demand::requested(&path)
                    && cached.borrow_dependent().tokens.is_none() =>
            {
                Arc::clone(&cached.borrow_owner().source)
            }
            Some(cached) => return cached,
            None => source,
        };
        on_parse();
        let cached = parse_program(&path, source, mode).map(Rc::new);
        self.entries.borrow_mut().insert(key, cached.clone());
        cached
    }
}
