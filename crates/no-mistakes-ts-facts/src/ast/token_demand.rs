use super::Token;
use super::{current_request_parse_cache, with_request_parse_cache};
use oxc_ast::ast::Program;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

thread_local! {
    static TOKEN_DEMAND: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

struct DemandGuard(Option<PathBuf>);

impl Drop for DemandGuard {
    fn drop(&mut self) {
        TOKEN_DEMAND.replace(self.0.take());
    }
}

pub(super) fn requested(path: &Path) -> bool {
    TOKEN_DEMAND.with(|demand| demand.borrow().as_deref() == Some(path))
}

pub fn with_token_demand<T>(path: &Path, enabled: bool, run: impl FnOnce() -> T) -> T {
    if !enabled {
        return run();
    }
    let _guard = DemandGuard(TOKEN_DEMAND.replace(Some(crate::path_norm::normalize_path(path))));
    with_request_parse_cache(run)
}

pub fn with_cached_tokens<T>(
    path: &Path,
    program: &Program<'_>,
    project: impl FnOnce(&[Token]) -> T,
) -> Option<T> {
    current_request_parse_cache()?.project_tokens(path, program, project)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn declared_demand_keeps_tokens_when_an_earlier_consumer_warms_the_cache() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/metrics/duplication/one-line.ts");
        let source: Arc<str> = std::fs::read_to_string(&path).unwrap().into();
        let mut parses = 0;
        with_token_demand(&path, true, || {
            let cache = current_request_parse_cache().unwrap();
            cache
                .with_program_observed(&path, source.clone(), || parses += 1, |_, _| ())
                .unwrap();
            cache
                .with_program_observed(
                    &path,
                    source,
                    || parses += 1,
                    |program, _| {
                        assert!(
                            with_cached_tokens(&path, program, |tokens| !tokens.is_empty())
                                .unwrap()
                        );
                    },
                )
                .unwrap();
        });
        assert_eq!(parses, 1);
    }
}
